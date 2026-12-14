//! #984 — an agent can work the library, forms and categories with MCP
//! tools alone: read and revert a library item, publish a form and read
//! what came in, save categories and file a page under them; each refused
//! where the admin refuses, and submissions never reach a user the admin
//! wouldn't show them to.
#![cfg(feature = "sqlite")]

use chrono::Utc;
use rustango::core::Column as _;
use rustango::mcp::{call_tool, CancelToken, McpAgent, McpContext, ProgressReporter};
use rustango::sql::{Auto, FetcherPool as _, Pool};
use rustango::tenancy::auth::User;
use rustango::tenancy::permissions::{Role, RolePermission, UserRole};
use serde_json::{json, Value};

use rustango_cms::category::{Category, PageCategory};
use rustango_cms::forms::submit::FormEntry;
use rustango_cms::page::{Page, PageStatus};
use rustango_cms::page_type_model::PageType;
use rustango_cms::permissions::PagePermission;
use rustango_cms::snippet::Snippet;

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

/// A non-superuser whose role holds exactly `codes`.
async fn user_with_codes(pool: &Pool, name: &str, codes: &[&str]) -> i64 {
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
    for code in codes {
        let mut rp = RolePermission { id: Auto::Unset, role_id: rid, codename: (*code).to_owned() };
        rp.save(pool).await.expect("grant");
    }
    let mut ur = UserRole { id: Auto::Unset, user_id: uid, role_id: rid };
    ur.save(pool).await.expect("membership");
    uid
}

fn data(out: &Value) -> Value {
    let text = out["content"][0]["text"].as_str().expect("text content");
    serde_json::from_str(text).expect("json result")
}

fn forbidden(r: Result<Value, String>) -> String {
    let e = r.expect_err("refused");
    assert!(e.contains("-32003") || e.contains("permission") || e.contains("denied"), "{e}");
    e
}

fn contact_form() -> Value {
    json!({
        "pages": [{ "sections": [{ "rows": [{ "columns": [{ "fields": [
            { "key": "email", "type": "email", "label": "Email" },
            { "key": "cv", "type": "file", "label": "CV" }
        ]}]}]}]}],
    })
}

#[tokio::test]
async fn a_library_item_is_read_and_reverted() {
    let pool = setup().await;
    let admin = superuser(&pool, "admin").await;
    let out = call(&pool, admin, "upsert_snippet", json!({ "type_name": "form", "title": "Contact" }))
        .await
        .expect("create");
    let id = data(&out)["snippet"]["id"].as_i64().expect("id");
    call(&pool, admin, "upsert_snippet", json!({ "type_name": "form", "id": id, "title": "Contact us" }))
        .await
        .expect("rename");

    let item = data(&call(&pool, admin, "get_library_item", json!({ "id": id })).await.expect("get"));
    assert_eq!(item["item"]["title"], "Contact us");
    assert_eq!(item["item"]["revisions"].as_array().map(Vec::len), Some(2), "{item}");

    let missing = call(&pool, admin, "revert_library_item", json!({ "id": id, "sequence": 9 })).await;
    assert!(missing.expect_err("no such revision").contains("no revision 9"));
    call(&pool, admin, "revert_library_item", json!({ "id": id, "sequence": 1 })).await.expect("revert");
    let row = Snippet::objects().where_(Snippet::id.eq(id)).first(&pool).await.expect("q").expect("row");
    assert_eq!(row.title, "Contact", "restored");
    let item = data(&call(&pool, admin, "get_library_item", json!({ "id": id })).await.expect("get"));
    assert_eq!(item["item"]["revisions"].as_array().map(Vec::len), Some(3), "the revert is a revision too");

    let reader = user_with_codes(&pool, "reader", &["cms_library.view"]).await;
    call(&pool, reader, "get_library_item", json!({ "id": id })).await.expect("view right reads");
    forbidden(call(&pool, reader, "revert_library_item", json!({ "id": id, "sequence": 2 })).await);
    let nobody = user_with_codes(&pool, "nobody", &["cms_page.view"]).await;
    forbidden(call(&pool, nobody, "get_library_item", json!({ "id": id })).await);
}

#[tokio::test]
async fn a_form_is_published_and_its_submissions_read_with_the_admins_right() {
    let pool = setup().await;
    let admin = superuser(&pool, "admin").await;
    let out = call(
        &pool,
        admin,
        "upsert_snippet",
        json!({ "type_name": "form", "title": "Apply", "data": contact_form() }),
    )
    .await
    .expect("create");
    let form = data(&out)["snippet"]["id"].as_i64().expect("id");
    let listed = data(&call(&pool, admin, "list_forms", json!({})).await.expect("list"));
    assert_eq!(listed["forms"][0]["unpublished_changes"], true, "{listed}");

    let editor = user_with_codes(&pool, "editor", &["cms_library.view", "cms_page.edit"]).await;
    forbidden(call(&pool, editor, "publish_form", json!({ "form_id": form })).await);
    call(&pool, admin, "publish_form", json!({ "form_id": form })).await.expect("publish");
    let listed = data(&call(&pool, admin, "list_forms", json!({})).await.expect("list"));
    assert_eq!(listed["forms"][0]["unpublished_changes"], false, "{listed}");

    for (i, email) in ["a@example.com", "b@example.com"].iter().enumerate() {
        let mut e = FormEntry {
            id: Auto::Unset,
            form_snippet_id: form,
            form_version: 1,
            source_page_id: 0,
            source_url: String::new(),
            data_json: json!({ "email": email, "cv": format!("k{i}-cv.pdf") }),
            locale: "en".to_owned(),
            ip: "203.0.113.9".to_owned(),
            submitted_at: Auto::Unset,
        };
        e.insert(&pool).await.expect("entry");
    }
    let subs = data(
        &call(&pool, editor, "list_form_submissions", json!({ "form_id": form, "limit": 1 }))
            .await
            .expect("the admin's view right reads submissions"),
    );
    assert_eq!(subs["total"], 2);
    let page = subs["submissions"].as_array().expect("rows");
    assert_eq!(page.len(), 1, "paged");
    assert_eq!(page[0]["answers"]["cv"]["file"], "cv.pdf");
    let url = page[0]["answers"]["cv"]["url"].as_str().expect("link");
    assert!(url.starts_with(&format!("/cms-admin/forms/{form}/submissions/file/k")), "{url}");

    // A per-type form grant doesn't open the admin's submissions screen,
    // so it doesn't open them here either.
    let typed = user_with_codes(&pool, "typed", &["cms_library_item__form.view", "cms_page.view"]).await;
    let refused = forbidden(call(&pool, typed, "list_form_submissions", json!({ "form_id": form })).await);
    assert!(!refused.contains("example.com"), "no answers leak in the refusal: {refused}");
    forbidden(call(&pool, typed, "list_forms", json!({})).await);
}

#[tokio::test]
async fn categories_are_saved_and_pages_filed_under_them() {
    let pool = setup().await;
    rustango_cms::category::upsert_taxonomy(&pool, &rustango_cms::category::CategoryTaxonomy)
        .await
        .expect("taxonomy");
    let admin = superuser(&pool, "admin").await;
    let mugs = data(
        &call(&pool, admin, "upsert_category", json!({ "taxonomy": "category", "name": "Mugs" }))
            .await
            .expect("create"),
    )["category"]["id"]
        .as_i64()
        .expect("id");
    let small = data(
        &call(&pool, admin, "upsert_category", json!({ "taxonomy": "category", "name": "Small", "parent_id": mugs }))
            .await
            .expect("child"),
    )["category"]["id"]
        .as_i64()
        .expect("id");
    let dup = call(&pool, admin, "upsert_category", json!({ "taxonomy": "category", "name": "Mugs" })).await;
    assert!(dup.expect_err("sibling slug taken").contains("mugs"));
    let cycle = call(&pool, admin, "upsert_category", json!({ "taxonomy": "category", "id": mugs, "parent_id": small })).await;
    assert!(cycle.expect_err("under its own child").contains("descendant"));
    call(&pool, admin, "upsert_category", json!({ "taxonomy": "category", "id": small, "name": "Small mugs" }))
        .await
        .expect("rename");
    let c = Category::objects().where_(Category::id.eq(small)).first(&pool).await.expect("q").expect("row");
    assert_eq!((c.name.as_str(), c.parent_id), ("Small mugs", Some(mugs)), "partial update keeps the parent");

    let listed = data(&call(&pool, admin, "list_taxonomies", json!({ "taxonomy": "category" })).await.expect("list"));
    assert_eq!(listed["taxonomies"][0]["categories"], 2, "{listed}");
    assert_eq!(listed["categories"].as_array().map(Vec::len), Some(2));

    let page = draft_page(&pool).await;
    let editor = user_with(&pool, "editor", page, &["view", "edit"]).await;
    call(&pool, editor, "set_page_categories", json!({ "page_id": page, "category_ids": [small, mugs] }))
        .await
        .expect("file the page");
    let mut rows: Vec<PageCategory> =
        PageCategory::objects().where_(PageCategory::page_id.eq(page)).fetch(&pool).await.expect("q");
    rows.sort_by_key(|r| r.sort_order);
    assert_eq!(rows.iter().map(|r| r.category_id).collect::<Vec<_>>(), vec![small, mugs]);
    let unknown = call(&pool, editor, "set_page_categories", json!({ "page_id": page, "category_ids": [9999] })).await;
    assert!(unknown.expect_err("not a category").contains("9999"));

    let viewer = user_with(&pool, "viewer", page, &["view"]).await;
    forbidden(call(&pool, viewer, "set_page_categories", json!({ "page_id": page, "category_ids": [] })).await);
    let nobody = user_with_codes(&pool, "nobody", &[]).await;
    forbidden(call(&pool, nobody, "upsert_category", json!({ "taxonomy": "category", "name": "X" })).await);
    forbidden(call(&pool, nobody, "list_taxonomies", json!({})).await);
}
