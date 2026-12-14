//! #979 — renaming a page through MCP `update_page` keeps its old
//! address alive, as the admin form does: a 301 from the old path for
//! the page and each descendant, listed in the tool result.
#![cfg(feature = "sqlite")]

use chrono::Utc;
use rustango::core::Column as _;
use rustango::mcp::{call_tool, CancelToken, McpAgent, McpContext, ProgressReporter};
use rustango::sql::{Auto, FetcherPool as _, Pool};
use rustango::tenancy::auth::User;
use rustango::tenancy::permissions::{Role, UserRole};
use serde_json::{json, Value};

use rustango_cms::page::{Page, PageStatus};
use rustango_cms::page_type_model::PageType;
use rustango_cms::permissions::PagePermission;

/// Every managed table the edit path might touch.
async fn setup() -> Pool {
    let pool = Pool::connect("sqlite::memory:").await.expect("mem pool");
    for entry in inventory::iter::<rustango::core::ModelEntry> {
        if !entry.schema.managed {
            continue;
        }
        let sql = rustango::migrate::ddl::create_table_if_not_exists_sql_with_dialect(
            pool.dialect(),
            entry.schema,
        );
        for stmt in sql.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            rustango::sql::raw_execute_pool(&pool, stmt, Vec::new())
                .await
                .unwrap_or_else(|e| panic!("ddl for {}: {e}", entry.schema.table));
        }
    }
    pool
}

async fn draft_page(pool: &Pool) -> i64 {
    let mut pt = PageType {
        id: Auto::Unset,
        app_label: "cms".to_owned(),
        type_name: "TestPage".to_owned(),
        verbose_name: "Test page".to_owned(),
        default_template: "page.html".to_owned(),
        view_mode: "auto".to_owned(),
        is_creatable: true,
        allowed_parent_types: json!([]),
        allowed_child_types: json!([]),
        workflow: String::new(),
        created_at: Auto::Unset,
        updated_at: Auto::Unset,
    };
    pt.save(pool).await.expect("page type");
    let mut p = Page {
        id: Auto::Unset,
        page_type_id: pt.id.get().copied().expect("type id"),
        title: "Draft".to_owned(),
        slug: "draft".to_owned(),
        path: "0001/".to_owned(),
        url_path: "/draft".to_owned(),
        preview_path: String::new(),
        template_override: String::new(),
        depth: 1,
        parent_id: None,
        locale_variant_of: None,
        alias_of: None,
        theme_id: None,
        sort_order: 0,
        status: PageStatus::Draft.as_str().to_owned(),
        published_at: None,
        last_published_at: None,
        go_live_at: None,
        expire_at: None,
        seo_title: String::new(),
        seo_description: String::new(),
        robots_index: true,
        sitemap_priority: 0.5,
        show_in_menus: true,
        og_title: String::new(),
        og_description: String::new(),
        og_image_media_id: None,
        twitter_card: "summary".to_owned(),
        notification_pre_published_sent: false,
        created_at: Auto::Unset,
        updated_at: Auto::Unset,
    };
    p.save(pool).await.expect("page");
    p.id.get().copied().expect("page id")
}

/// A non-superuser holding exactly `actions` on `page`.
async fn user_with(pool: &Pool, name: &str, page: i64, actions: &[&str]) -> i64 {
    let mut u = User {
        id: Auto::Unset,
        username: name.to_owned(),
        password_hash: String::new(),
        email: None,
        is_superuser: false,
        active: true,
        created_at: Utc::now(),
        data: json!({}),
        password_changed_at: None,
        sessions_revoked_at: None,
    };
    u.save(pool).await.expect("user");
    let uid = u.id.get().copied().expect("user id");
    let mut role = Role { id: Auto::Unset, name: name.to_owned(), description: String::new(), data: json!({}) };
    role.save(pool).await.expect("role");
    let rid = role.id.get().copied().expect("role id");
    for action in actions {
        let mut g = PagePermission {
            id: Auto::Unset,
            page_id: page,
            role_id: rid,
            permission: (*action).to_owned(),
            created_at: Auto::Unset,
        };
        g.save(pool).await.expect("grant");
    }
    let mut ur = UserRole { id: Auto::Unset, user_id: uid, role_id: rid };
    ur.save(pool).await.expect("membership");
    uid
}

async fn update_page(pool: &Pool, uid: i64, args: Value) -> Result<Value, String> {
    let ctx = McpContext {
        pool: pool.clone(),
        agent: McpAgent {
            agent_id: 1,
            org_id: 1,
            tenant: "t".to_owned(),
            skills: Vec::new(),
            tools: vec!["update_page".to_owned()],
            user_id: Some(uid),
            jti: "j".to_owned(),
            secret_prefix: String::new(),
        },
        progress: ProgressReporter::disabled(),
        cancel: CancelToken::default(),
    };
    let out = call_tool(ctx, json!({ "name": "update_page", "arguments": args }))
        .await
        .map_err(|e| format!("{e:?}"))?;
    if out.get("isError").and_then(Value::as_bool) == Some(true) {
        return Err(out.to_string());
    }
    Ok(out)
}

async fn redirects(pool: &Pool) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = rustango_cms::redirect::Redirect::objects()
        .fetch(pool)
        .await
        .expect("redirects")
        .into_iter()
        .map(|r| (r.from_path, r.to_path))
        .collect();
    rows.sort();
    rows
}

async fn publish(pool: &Pool, id: i64) {
    let mut p = Page::objects().where_(Page::id.eq(id)).first(pool).await.expect("q").expect("page");
    p.status = PageStatus::Published.as_str().to_owned();
    p.published_at = Some(Utc::now());
    p.save(pool).await.expect("publish");
}

#[tokio::test]
async fn renaming_a_page_redirects_its_old_address() {
    let pool = setup().await;
    let page = draft_page(&pool).await;
    publish(&pool, page).await;
    let editor = user_with(&pool, "editor", page, &["view", "edit", "publish"]).await;

    let out = update_page(&pool, editor, json!({ "page_id": page, "slug": "draft-old" }))
        .await
        .expect("rename");
    assert_eq!(
        redirects(&pool).await,
        vec![("/draft".to_owned(), "/draft-old".to_owned())],
        "old address redirects to the new one"
    );
    assert!(out.to_string().contains("redirects_created"), "result reports the redirects: {out}");
}

#[tokio::test]
async fn renaming_a_draft_redirects_its_old_address() {
    let pool = setup().await;
    let page = draft_page(&pool).await;
    let editor = user_with(&pool, "editor", page, &["view", "edit"]).await;
    update_page(&pool, editor, json!({ "page_id": page, "slug": "draft-old" }))
        .await
        .expect("rename");
    assert_eq!(redirects(&pool).await, vec![("/draft".to_owned(), "/draft-old".to_owned())]);
}

/// The live-site shape: a page under the home page, which is served at `/`.
#[tokio::test]
async fn renaming_a_page_under_home_redirects_its_old_address() {
    let pool = setup().await;
    let home = draft_page(&pool).await;
    let mut h = Page::objects().where_(Page::id.eq(home)).first(&pool).await.expect("q").expect("home");
    h.slug = "home".to_owned();
    h.url_path = "/".to_owned();
    h.save(&pool).await.expect("home at /");
    let mut child = h.clone();
    child.id = Auto::Unset;
    child.title = "Landing".to_owned();
    child.slug = "landing-preview".to_owned();
    child.path = "00010001/".to_owned();
    child.url_path = "/landing-preview".to_owned();
    child.depth = 2;
    child.parent_id = Some(home);
    child.save(&pool).await.expect("child");
    let child = child.id.get().copied().expect("child id");
    publish(&pool, child).await;
    let editor = user_with(&pool, "editor", child, &["view", "edit", "publish"]).await;

    update_page(&pool, editor, json!({ "page_id": child, "slug": "landing-preview-old" }))
        .await
        .expect("rename");
    assert_eq!(
        redirects(&pool).await,
        vec![("/landing-preview".to_owned(), "/landing-preview-old".to_owned())]
    );
}
