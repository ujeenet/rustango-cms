//! #982 — an agent manages redirects with MCP tools: lists them by path,
//! adds one for an old address, changes and deletes it; refused where the
//! admin refuses (a loop, a live page at the old address) and without the
//! redirect permissions.
#![cfg(feature = "sqlite")]

use chrono::Utc;
use rustango::core::Column as _;
use rustango::mcp::{call_tool, CancelToken, McpAgent, McpContext, ProgressReporter};
use rustango::sql::{Auto, Pool};
use rustango::tenancy::auth::User;
use rustango::tenancy::permissions::{Role, RolePermission, UserRole};
use serde_json::{json, Value};

use rustango_cms::page::{Page, PageStatus};
use rustango_cms::page_type_model::PageType;
use rustango_cms::redirect::Redirect;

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

/// A page at `/<slug>`, published or draft.
async fn page_at(pool: &Pool, slug: &str, status: PageStatus) -> i64 {
    let mut pt = PageType {
        id: Auto::Unset,
        app_label: "cms".to_owned(),
        type_name: format!("T_{slug}"),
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
        title: slug.to_owned(),
        slug: slug.to_owned(),
        path: "0001/".to_owned(),
        url_path: format!("/{slug}"),
        preview_path: String::new(),
        template_override: String::new(),
        depth: 1,
        parent_id: None,
        locale_variant_of: None,
        alias_of: None,
        theme_id: None,
        sort_order: 0,
        status: status.as_str().to_owned(),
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

/// A non-superuser holding exactly `codenames`.
async fn user_with(pool: &Pool, name: &str, codenames: &[&str]) -> i64 {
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
    for code in codenames {
        let mut rp = RolePermission { id: Auto::Unset, role_id: rid, codename: (*code).to_owned() };
        rp.save(pool).await.expect("role perm");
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
    Ok(out["structuredContent"].clone())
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

async fn rule(pool: &Pool, from: &str) -> Option<Redirect> {
    Redirect::objects().where_(Redirect::from_path.eq(from.to_owned())).first(pool).await.expect("q")
}

#[tokio::test]
async fn create_update_list_and_delete() {
    let pool = setup().await;
    let target = page_at(&pool, "new-home", PageStatus::Published).await;
    let editor = user_with(
        &pool,
        "editor",
        &["cms_redirect.view", "cms_redirect.add", "cms_redirect.edit", "cms_redirect.delete"],
    )
    .await;

    let out = call(&pool, editor, "upsert_redirect", json!({ "from_path": "/old-home", "to_page_id": target }))
        .await
        .expect("create to a page");
    assert_eq!(out["action"], "created");
    assert_eq!(out["redirect"]["to_path"], "/new-home", "page snapshot: {out}");
    assert_eq!(out["redirect"]["status"], 301);
    let r = rule(&pool, "/old-home").await.expect("stored");
    assert_eq!(r.to_page_id, Some(target));

    // Same from-path again changes that rule rather than duplicating it.
    let out = call(
        &pool,
        editor,
        "upsert_redirect",
        json!({ "from_path": "/old-home", "to_url": "https://example.com/x", "status": 302 }),
    )
    .await
    .expect("update by from-path");
    assert_eq!(out["action"], "updated");
    let r = rule(&pool, "/old-home").await.expect("stored");
    assert_eq!(r.to_path, "https://example.com/x");
    assert_eq!(r.to_page_id, None);
    assert!(!r.is_permanent);

    let id = r.id.get().copied().expect("id");
    call(&pool, editor, "upsert_redirect", json!({ "id": id, "from_path": "/old-home", "enabled": false }))
        .await
        .expect("disable");
    let r = rule(&pool, "/old-home").await.expect("stored");
    assert!(!r.is_active, "disabled");
    assert_eq!(r.to_path, "https://example.com/x", "destination kept on a partial change");

    call(&pool, editor, "upsert_redirect", json!({ "from_path": "/other", "to_url": "/new-home" }))
        .await
        .expect("second rule");
    let out = call(&pool, editor, "list_redirects", json!({ "path": "old" })).await.expect("list");
    assert_eq!(out["total"], 1, "filtered by path: {out}");
    assert_eq!(out["redirects"][0]["from_path"], "/old-home");
    let out = call(&pool, editor, "list_redirects", json!({ "enabled": true })).await.expect("list");
    assert_eq!(out["total"], 1, "only enabled: {out}");

    call(&pool, editor, "delete_redirect", json!({ "id": id })).await.expect("delete");
    assert!(rule(&pool, "/old-home").await.is_none());
    let gone = call(&pool, editor, "delete_redirect", json!({ "id": id })).await;
    assert!(gone.expect_err("already gone").contains("not found"));
}

#[tokio::test]
async fn loops_and_live_pages_are_refused() {
    let pool = setup().await;
    let admin = superuser(&pool, "admin").await;
    page_at(&pool, "about", PageStatus::Published).await;
    page_at(&pool, "drafty", PageStatus::Draft).await;

    let looped = call(&pool, admin, "upsert_redirect", json!({ "from_path": "/a", "to_url": "/a" })).await;
    assert!(looped.expect_err("loop").contains("loop"));

    let live = call(&pool, admin, "upsert_redirect", json!({ "from_path": "/about", "to_url": "/team" })).await;
    assert!(live.expect_err("a live page wins").contains("overrides_live"));
    assert!(rule(&pool, "/about").await.is_none(), "nothing written when refused");

    call(
        &pool,
        admin,
        "upsert_redirect",
        json!({ "from_path": "/about", "to_url": "/team", "overrides_live": true }),
    )
    .await
    .expect("explicit override");
    call(&pool, admin, "upsert_redirect", json!({ "from_path": "/drafty", "to_url": "/team" }))
        .await
        .expect("a draft page is not live");

    // A rule the admin saved under a live page (with its warning) can
    // still be changed or turned off.
    page_at(&pool, "contact", PageStatus::Published).await;
    let mut hidden = Redirect {
        id: Auto::Unset,
        from_path: "/contact".to_owned(),
        to_path: "/team".to_owned(),
        is_permanent: true,
        note: String::new(),
        hit_count: 0,
        overrides_live: false,
        from_page_id: None,
        to_page_id: None,
        is_active: true,
        disabled_reason: String::new(),
        last_hit_at: None,
        created_at: Auto::Unset,
        updated_at: Auto::Unset,
    };
    hidden.insert(&pool).await.expect("admin-saved rule");
    call(&pool, admin, "upsert_redirect", json!({ "from_path": "/contact", "enabled": false }))
        .await
        .expect("an existing hidden rule can be disabled");
    assert!(!rule(&pool, "/contact").await.expect("kept").is_active);

    let missing = call(&pool, admin, "upsert_redirect", json!({ "from_path": "/x" })).await;
    assert!(missing.expect_err("no destination").contains("to_page_id"));
    let bad = call(&pool, admin, "upsert_redirect", json!({ "from_path": "/x", "to_url": "/y", "status": 307 })).await;
    assert!(bad.expect_err("not 301/302").contains("301"));
}

#[tokio::test]
async fn each_tool_needs_its_redirect_permission() {
    let pool = setup().await;
    let viewer = user_with(&pool, "viewer", &["cms_redirect.view"]).await;
    let adder = user_with(&pool, "adder", &["cms_redirect.add"]).await;
    let nobody = user_with(&pool, "nobody", &[]).await;

    assert!(call(&pool, nobody, "list_redirects", json!({})).await.is_err(), "listing needs view");
    let denied = call(&pool, viewer, "upsert_redirect", json!({ "from_path": "/a", "to_url": "/b" })).await;
    assert!(denied.expect_err("view can't add").contains("cms_redirect.add"));

    call(&pool, adder, "upsert_redirect", json!({ "from_path": "/a", "to_url": "/b" })).await.expect("add");
    let denied = call(&pool, adder, "upsert_redirect", json!({ "from_path": "/a", "to_url": "/c" })).await;
    assert!(denied.expect_err("add can't change").contains("cms_redirect.edit"));
    let id = rule(&pool, "/a").await.and_then(|r| r.id.get().copied()).expect("id");
    let denied = call(&pool, adder, "delete_redirect", json!({ "id": id })).await;
    assert!(denied.expect_err("add can't delete").contains("cms_redirect.delete"));
}
