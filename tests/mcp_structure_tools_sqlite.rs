//! #978 — an agent can put a page on its own type with MCP tools alone:
//! create the type, move the page onto it (id, URL and template override
//! kept, the old type's fields dropped and named), and delete the page it
//! replaced; each refused where the admin refuses.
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

async fn call(pool: &Pool, uid: i64, tool: &str, args: Value) -> Result<Value, String> {
    let ctx = McpContext {
        pool: pool.clone(),
        agent: McpAgent {
            agent_id: 1,
            org_id: 1,
            tenant: "t".to_owned(),
            skills: Vec::new(),
            tools: vec![tool.to_owned()],
            user_id: Some(uid),
            jti: "j".to_owned(),
            secret_prefix: String::new(),
        },
        progress: ProgressReporter::disabled(),
        cancel: CancelToken::default(),
    };
    let out = call_tool(ctx, json!({ "name": tool, "arguments": args }))
        .await
        .map_err(|e| format!("{e:?}"))?;
    if out.get("isError").and_then(Value::as_bool) == Some(true) {
        return Err(out.to_string());
    }
    Ok(out)
}

async fn superuser(pool: &Pool, name: &str) -> i64 {
    let mut u = User {
        id: Auto::Unset,
        username: name.to_owned(),
        password_hash: String::new(),
        email: None,
        is_superuser: true,
        active: true,
        created_at: Utc::now(),
        data: json!({}),
        password_changed_at: None,
        sessions_revoked_at: None,
    };
    u.save(pool).await.expect("superuser");
    u.id.get().copied().expect("id")
}

/// The built-in Error page type's row, as the seed makes it.
async fn error_page_type(pool: &Pool) -> i64 {
    let mut pt = PageType {
        id: Auto::Unset,
        app_label: "cms".to_owned(),
        type_name: "ErrorPage".to_owned(),
        verbose_name: "Error page".to_owned(),
        default_template: "error_page.html".to_owned(),
        view_mode: "auto".to_owned(),
        is_creatable: true,
        allowed_parent_types: json!([]),
        allowed_child_types: json!([]),
        workflow: String::new(),
        created_at: Auto::Unset,
        updated_at: Auto::Unset,
    };
    pt.save(pool).await.expect("ErrorPage type");
    pt.id.get().copied().expect("id")
}

async fn page_row(pool: &Pool, id: i64) -> Page {
    Page::objects().where_(Page::id.eq(id)).first(pool).await.expect("q").expect("page")
}

#[tokio::test]
async fn landing_page_moves_onto_its_own_type() {
    let pool = setup().await;
    let admin = superuser(&pool, "admin").await;
    // The agent's earlier workaround: a landing page filed as an Error page.
    let landing = draft_page(&pool).await;
    let err_type = error_page_type(&pool).await;
    let mut p = page_row(&pool, landing).await;
    p.page_type_id = err_type;
    p.template_override = "landing.html".to_owned();
    p.save(&pool).await.expect("as error page");
    let mut ext = rustango_cms::error_pages::ErrorPageExt {
        id: Auto::Unset,
        page_id: landing,
        status_code: "404".to_owned(),
        body: None,
    };
    ext.insert(&pool).await.expect("ext row");

    let out = call(&pool, admin, "create_page_type", json!({ "verbose_name": "Landing page" }))
        .await
        .expect("create type");
    assert!(out.to_string().contains("landing_page"), "identifier derived: {out}");

    let out = call(&pool, admin, "change_page_type", json!({ "page_id": landing, "page_type": "landing_page" }))
        .await
        .expect("retype");
    assert!(out.to_string().contains("status_code"), "dropped field named: {out}");
    let p = page_row(&pool, landing).await;
    assert_eq!(p.url_path, "/draft", "address kept");
    assert_eq!(p.template_override, "landing.html", "template override kept");
    let left = rustango_cms::error_pages::ErrorPageExt::objects()
        .where_(rustango_cms::error_pages::ErrorPageExt::page_id.eq(landing))
        .fetch(&pool)
        .await
        .expect("q");
    assert!(left.is_empty(), "old type's row dropped");

    let again = call(&pool, admin, "create_page_type", json!({ "verbose_name": "Landing page" })).await;
    assert!(again.expect_err("identifier taken").contains("already exists"));
    let code = call(&pool, admin, "update_page_type", json!({ "type_name": "ErrorPage", "verbose_name": "X" })).await;
    assert!(code.expect_err("code types are read-only").contains("code"));
    call(&pool, admin, "update_page_type", json!({ "type_name": "landing_page", "verbose_name": "Landing" }))
        .await
        .expect("rename admin-made type");
}

#[tokio::test]
async fn placement_rules_and_rights_are_kept() {
    let pool = setup().await;
    let admin = superuser(&pool, "admin").await;
    let page = draft_page(&pool).await;
    call(&pool, admin, "create_page_type", json!({ "verbose_name": "Section", "allowed_parents": ["TestPage"] }))
        .await
        .expect("create");
    let refused = call(&pool, admin, "change_page_type", json!({ "page_id": page, "page_type": "section" })).await;
    assert!(refused.expect_err("a root page can't take a type that needs a parent").contains("TestPage"));

    let editor = user_with(&pool, "editor", page, &["view", "edit"]).await;
    let refused = call(&pool, editor, "create_page_type", json!({ "verbose_name": "Other" })).await;
    assert!(refused.is_err(), "creating a type needs the builder permission");
    let refused = call(&pool, editor, "delete_page", json!({ "page_id": page })).await;
    assert!(refused.is_err(), "deleting needs the delete right");
}

#[tokio::test]
async fn delete_page_follows_the_admin_rules() {
    let pool = setup().await;
    let page = draft_page(&pool).await;
    let deleter = user_with(&pool, "deleter", page, &["view", "edit", "delete"]).await;

    let mut p = page_row(&pool, page).await;
    p.status = "archived".to_owned();
    p.save(&pool).await.expect("archive");
    let refused = call(&pool, deleter, "delete_page", json!({ "page_id": page })).await;
    assert!(refused.expect_err("archived pages are kept").contains("archived"));

    p.status = "draft".to_owned();
    p.save(&pool).await.expect("unarchive");
    call(&pool, deleter, "delete_page", json!({ "page_id": page })).await.expect("delete");
    assert!(Page::objects().where_(Page::id.eq(page)).first(&pool).await.expect("q").is_none());
}
