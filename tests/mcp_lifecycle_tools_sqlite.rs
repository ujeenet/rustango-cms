//! #981 — the rest of a page's life from MCP: move it (placement rules
//! kept), clone it, schedule it, list and revert its revisions, mint a
//! preview link, set who can view it; each refused where the admin refuses.
#![cfg(feature = "sqlite")]

use chrono::Utc;
use rustango::core::Column as _;
use rustango::mcp::{call_tool, CancelToken, McpAgent, McpContext, ProgressReporter};
use rustango::sql::{Auto, Pool};
use rustango::tenancy::auth::User;
use rustango::auth::permissions::{Role, UserRole};
use serde_json::{json, Value};

use rustango_cms::page::{Page, PageStatus};
use rustango_cms::page_type_model::PageType;
use rustango_cms::permissions::PagePermission;
use rustango_cms::tree_ops::NewPage;
use rustango_cms::view_restriction::PageViewRestriction;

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
            rustango::sql::raw_execute_pool(stmt, Vec::new(), &pool)
                .await
                .unwrap_or_else(|e| panic!("ddl for {}: {e}", entry.schema.table));
        }
    }
    pool
}

async fn page_type(pool: &Pool, name: &str, parents: &[&str], children: &[&str]) -> i64 {
    let mut pt = PageType {
        id: Auto::Unset,
        app_label: "cms".to_owned(),
        type_name: name.to_owned(),
        verbose_name: name.to_owned(),
        default_template: "page.html".to_owned(),
        view_mode: "auto".to_owned(),
        is_creatable: true,
        allowed_parent_types: json!(parents),
        allowed_child_types: json!(children),
        workflow: String::new(),
        created_at: Auto::Unset,
        updated_at: Auto::Unset,
    };
    pt.save(pool).await.expect("page type");
    pt.id.get().copied().expect("type id")
}

async fn root(pool: &Pool, type_id: i64, slug: &str) -> Page {
    Page::create_root_pool(pool, NewPage::new(type_id, slug, slug)).await.expect("root")
}

async fn child(pool: &Pool, parent: &Page, type_id: i64, slug: &str) -> Page {
    Page::create_child_pool(pool, parent, NewPage::new(type_id, slug, slug)).await.expect("child")
}

fn id(p: &Page) -> i64 {
    p.id.get().copied().expect("id")
}

/// A draft root page of a type without placement rules.
async fn draft_page(pool: &Pool) -> i64 {
    let pt = page_type(pool, "TestPage", &[], &[]).await;
    id(&root(pool, pt, "draft").await)
}

/// A non-superuser holding exactly `actions` on `page`; returns (user, role).
async fn user_with(pool: &Pool, name: &str, page: i64, actions: &[&str]) -> (i64, i64) {
    let mut u = User::new(name.to_owned(), String::new());
    u.save(pool).await.expect("user");
    let uid = u.id.get().copied().expect("user id");
    let mut role = Role { id: Auto::Unset, name: name.to_owned(), description: String::new(), data: json!({}), managed: false };
    role.save(pool).await.expect("role");
    let rid = role.id.get().copied().expect("role id");
    grant(pool, rid, page, actions).await;
    let mut ur = UserRole { id: Auto::Unset, user_id: uid, role_id: rid };
    ur.save(pool).await.expect("membership");
    (uid, rid)
}

async fn grant(pool: &Pool, role: i64, page: i64, actions: &[&str]) {
    for action in actions {
        let mut g = PagePermission {
            id: Auto::Unset,
            page_id: page,
            role_id: role,
            permission: (*action).to_owned(),
            created_at: Auto::Unset,
        };
        g.save(pool).await.expect("grant");
    }
}

async fn call(pool: &Pool, uid: i64, tool: &str, args: Value) -> Result<Value, String> {
    let ctx = McpContext {
        pool: pool.clone(),
        agent: McpAgent {
            agent_id: rustango::auth::AgentId::new(1),
            org_id: 1,
            tenant: "t".to_owned(),
            skills: Vec::new(),
            tools: vec![tool.to_owned()],
            user_id: Some(rustango::auth::UserId::new(uid)),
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
    let mut u = User::new(name.to_owned(), String::new());
    u.is_superuser = true;
    u.save(pool).await.expect("superuser");
    u.id.get().copied().expect("id")
}

async fn page_row(pool: &Pool, id: i64) -> Page {
    Page::objects().where_(Page::id.eq(id)).first(pool).await.expect("q").expect("page")
}

/// The tool's JSON result, out of the MCP content envelope.
fn payload(out: &Value) -> Value {
    let text = out["content"][0]["text"].as_str().expect("text content");
    serde_json::from_str(text).expect("json payload")
}

/// `holder` takes the edit lock on `page`.
async fn lock(pool: &Pool, page: i64, holder: i64) {
    rustango_cms::lock::acquire(pool, page, holder, false).await.expect("lock");
}

#[tokio::test]
async fn move_page_follows_the_placement_rules() {
    let pool = setup().await;
    let admin = superuser(&pool, "admin").await;
    let home_t = page_type(&pool, "Home", &[], &[]).await;
    let blog_t = page_type(&pool, "Blog", &[], &["Post"]).await;
    let post_t = page_type(&pool, "Post", &["Blog"], &[]).await;
    let home = root(&pool, home_t, "home").await;
    let blog = child(&pool, &home, blog_t, "blog").await;
    let news = child(&pool, &home, blog_t, "news").await;
    let post = child(&pool, &blog, post_t, "post").await;
    let about = child(&pool, &home, home_t, "about").await;

    let refused = call(&pool, admin, "move_page", json!({ "page_id": id(&about), "new_parent_id": id(&news) })).await;
    assert!(refused.expect_err("Blog takes only posts").contains("allowed_child_types"));
    let refused = call(&pool, admin, "move_page", json!({ "page_id": id(&post), "new_parent_id": id(&home) })).await;
    assert!(refused.expect_err("a post lives under a blog").contains("allowed_parent_types"));
    let refused = call(&pool, admin, "move_page", json!({ "page_id": id(&post) })).await;
    assert!(refused.expect_err("a post can't be a root").contains("root"));
    let refused = call(&pool, admin, "move_page", json!({ "page_id": id(&blog), "new_parent_id": id(&post) })).await;
    assert!(refused.expect_err("not under its own descendant").contains("descendant"));
    let refused = call(&pool, admin, "move_page", json!({ "page_id": id(&post), "new_parent_id": 9999 })).await;
    assert!(refused.expect_err("unknown parent").contains("not found"));

    let out = call(&pool, admin, "move_page", json!({ "page_id": id(&post), "new_parent_id": id(&news) }))
        .await
        .expect("move post to news");
    assert!(out.to_string().contains("moved"), "{out}");
    let moved = page_row(&pool, id(&post)).await;
    assert_eq!(moved.parent_id, Some(id(&news)));
    assert!(moved.url_path.contains("news"), "address follows: {}", moved.url_path);

    let out = call(&pool, admin, "move_page", json!({ "page_id": id(&about) })).await.expect("to the root");
    assert!(out.to_string().contains("moved"));
    assert_eq!(page_row(&pool, id(&about)).await.parent_id, None);
}

/// The admin's move route needs the edit right on the moved page; so does the tool.
#[tokio::test]
async fn move_page_needs_the_edit_right_on_the_page() {
    let pool = setup().await;
    let home_t = page_type(&pool, "Home", &[], &[]).await;
    let home = root(&pool, home_t, "home").await;
    let a = child(&pool, &home, home_t, "a").await;
    let b = child(&pool, &home, home_t, "b").await;
    let leaf = child(&pool, &a, home_t, "leaf").await;

    let (viewer, _) = user_with(&pool, "viewer", id(&leaf), &["view"]).await;
    let refused = call(&pool, viewer, "move_page", json!({ "page_id": id(&leaf), "new_parent_id": id(&b) })).await;
    assert!(refused.expect_err("no edit right").contains("edit"));
    assert_eq!(page_row(&pool, id(&leaf)).await.parent_id, Some(id(&a)), "nothing moved");

    let (mover, _) = user_with(&pool, "mover", id(&leaf), &["view", "edit"]).await;
    call(&pool, mover, "move_page", json!({ "page_id": id(&leaf), "new_parent_id": id(&b) }))
        .await
        .expect("move with the edit right");
    assert_eq!(page_row(&pool, id(&leaf)).await.parent_id, Some(id(&b)));
}

/// Out from under a private page, a page is public: that takes the publish right.
/// So does a rule of its own that lets more people in.
#[tokio::test]
async fn an_editor_cannot_open_a_page_by_moving_it() {
    let pool = setup().await;
    let admin = superuser(&pool, "admin").await;
    let home_t = page_type(&pool, "Home", &[], &[]).await;
    let home = root(&pool, home_t, "home").await;
    let private = child(&pool, &home, home_t, "private").await;
    let other = child(&pool, &home, home_t, "other").await;
    let open = child(&pool, &home, home_t, "open").await;
    let leaf = child(&pool, &private, home_t, "leaf").await;
    for p in [&private, &other] {
        call(&pool, admin, "set_page_privacy", json!({ "page_id": id(p), "kind": "groups", "group_ids": [3] })).await.expect("private");
    }
    let (writer, _) = user_with(&pool, "writer", id(&leaf), &["view", "edit"]).await;
    let to = |parent: Option<i64>| json!({ "page_id": id(&leaf), "new_parent_id": parent });
    for parent in [Some(id(&open)), None] {
        let refused = call(&pool, writer, "move_page", to(parent)).await;
        assert!(refused.expect_err("needs publish").contains("publish"));
        assert_eq!(page_row(&pool, id(&leaf)).await.parent_id, Some(id(&private)));
    }
    let refused = call(&pool, writer, "set_page_privacy", json!({ "page_id": id(&leaf), "kind": "login" })).await;
    assert!(refused.expect_err("a looser rule of its own").contains("publish"));

    call(&pool, writer, "move_page", to(Some(id(&other)))).await.expect("as private there");
    let (publisher, _) = user_with(&pool, "publisher", id(&leaf), &["view", "edit", "publish"]).await;
    call(&pool, publisher, "move_page", to(Some(id(&open)))).await.expect("with the publish right");
    assert_eq!(page_row(&pool, id(&leaf)).await.parent_id, Some(id(&open)));
}

#[tokio::test]
async fn clone_page_copies_as_a_draft_sibling() {
    let pool = setup().await;
    let admin = superuser(&pool, "admin").await;
    let home_t = page_type(&pool, "Home", &[], &[]).await;
    let home = root(&pool, home_t, "home").await;
    let src = child(&pool, &home, home_t, "about").await;
    let mut p = page_row(&pool, id(&src)).await;
    p.status = PageStatus::Published.as_str().to_owned();
    p.seo_title = "About us".to_owned();
    p.save(&pool).await.expect("publish source");

    let out = payload(&call(&pool, admin, "clone_page", json!({ "page_id": id(&src) })).await.expect("clone"));
    let copy = page_row(&pool, out["page"]["id"].as_i64().expect("new id")).await;
    assert_eq!(copy.title, "about (copy)");
    assert_eq!(copy.slug, "about-copy");
    assert_eq!(copy.parent_id, Some(id(&home)), "a sibling of the source");
    assert_eq!(copy.status, PageStatus::Draft.as_str(), "copies start as drafts");
    assert_eq!(copy.seo_title, "About us", "content copied");

    let out = payload(&call(&pool, admin, "clone_page", json!({ "page_id": id(&src) })).await.expect("again"));
    assert_eq!(out["page"]["slug"], "about-copy-2", "slug deduped");

    let (editor, _) = user_with(&pool, "editor", id(&src), &["view", "edit"]).await;
    let refused = call(&pool, editor, "clone_page", json!({ "page_id": id(&src) })).await;
    assert!(refused.expect_err("cloning needs the add right").contains("add"));
}

#[tokio::test]
async fn schedule_page_sets_and_clears_dates_as_the_editor_may() {
    let pool = setup().await;
    let page = draft_page(&pool).await;
    let later = (Utc::now() + chrono::Duration::days(3)).format("%Y-%m-%dT%H:%M:00Z").to_string();
    let end = (Utc::now() + chrono::Duration::days(10)).format("%Y-%m-%dT%H:%M:00Z").to_string();

    // Scheduling puts the page live later: the publish right is needed.
    let (editor, _) = user_with(&pool, "editor", page, &["view", "edit"]).await;
    let refused = call(&pool, editor, "schedule_page", json!({ "page_id": page, "go_live_at": later })).await;
    assert!(refused.expect_err("needs publish").contains("publish"));
    assert_eq!(page_row(&pool, page).await.status, PageStatus::Draft.as_str(), "nothing written");
    // An expiry alone puts nothing live.
    call(&pool, editor, "schedule_page", json!({ "page_id": page, "expire_at": end }))
        .await
        .expect("expiry without publish");
    assert!(page_row(&pool, page).await.expire_at.is_some());

    let (publisher, _) = user_with(&pool, "publisher", page, &["view", "edit", "publish"]).await;
    let refused = call(&pool, publisher, "schedule_page", json!({ "page_id": page, "go_live_at": "2001-01-01T00:00:00Z" })).await;
    assert!(refused.expect_err("past date").contains("publish_page"));
    let refused = call(&pool, publisher, "schedule_page", json!({ "page_id": page, "go_live_at": "next week" })).await;
    assert!(refused.expect_err("not a time").contains("RFC 3339"));
    let refused = call(&pool, publisher, "schedule_page", json!({ "page_id": page })).await;
    assert!(refused.is_err(), "nothing to change");

    let out = call(&pool, publisher, "schedule_page", json!({ "page_id": page, "go_live_at": later }))
        .await
        .expect("schedule");
    assert!(out.to_string().contains("scheduled"), "{out}");
    let p = page_row(&pool, page).await;
    assert_eq!(p.status, PageStatus::Scheduled.as_str());
    assert!(p.go_live_at.is_some());

    call(&pool, publisher, "schedule_page", json!({ "page_id": page, "go_live_at": null }))
        .await
        .expect("clear go-live");
    let p = page_row(&pool, page).await;
    assert_eq!(p.go_live_at, None);
    assert_eq!(p.status, PageStatus::Draft.as_str(), "unscheduled pages are drafts again");
    assert!(p.expire_at.is_some(), "the expiry was kept");

    lock(&pool, page, editor).await;
    let refused = call(&pool, publisher, "schedule_page", json!({ "page_id": page, "go_live_at": later })).await;
    assert!(refused.expect_err("locked by the editor").contains("locked"));
}

#[tokio::test]
async fn revisions_list_and_revert() {
    let pool = setup().await;
    let admin = superuser(&pool, "admin").await;
    let page = draft_page(&pool).await;
    call(&pool, admin, "update_page", json!({ "page_id": page, "title": "One" })).await.expect("rev 1");
    call(&pool, admin, "update_page", json!({ "page_id": page, "title": "Two" })).await.expect("rev 2");

    let (viewer, _) = user_with(&pool, "viewer", page, &["view"]).await;
    let out = payload(&call(&pool, viewer, "list_page_revisions", json!({ "page_id": page })).await.expect("list"));
    let revs = out["revisions"].as_array().expect("revisions");
    assert_eq!(revs.len(), 2);
    assert_eq!(revs[0]["title"], "Two", "newest first");
    assert_eq!(revs[0]["author"], "admin");
    let first = revs[1]["id"].as_i64().expect("rev id");
    let older = payload(
        &call(&pool, viewer, "list_page_revisions", json!({ "page_id": page, "before_sequence": revs[0]["sequence"] }))
            .await
            .expect("page back"),
    );
    assert_eq!(older["revisions"].as_array().map(Vec::len), Some(1));

    let refused = call(&pool, viewer, "revert_page", json!({ "page_id": page, "revision_id": first })).await;
    assert!(refused.expect_err("revert needs edit").contains("edit"));
    let (stranger, _) = user_with(&pool, "stranger", page, &[]).await;
    assert!(call(&pool, stranger, "list_page_revisions", json!({ "page_id": page })).await.is_err());

    let other = draft_page_under_new_type(&pool).await;
    let refused = call(&pool, admin, "revert_page", json!({ "page_id": other, "revision_id": first })).await;
    assert!(refused.expect_err("another page's revision").contains("no revision"));

    let out = call(&pool, admin, "revert_page", json!({ "page_id": page, "revision_id": first })).await.expect("revert");
    assert!(out.to_string().contains("reverted"), "{out}");
    assert_eq!(page_row(&pool, page).await.title, "One");
    let out = payload(&call(&pool, admin, "list_page_revisions", json!({ "page_id": page })).await.expect("list"));
    assert_eq!(out["revisions"].as_array().map(Vec::len), Some(3), "the revert is a revision");

    let (editor, _) = user_with(&pool, "editor", page, &["view", "edit"]).await;
    lock(&pool, page, admin).await;
    let refused = call(&pool, editor, "revert_page", json!({ "page_id": page, "revision_id": first })).await;
    assert!(refused.expect_err("locked by admin").contains("locked"));
}

/// A second root page, so a revision of the first can be asked of it.
async fn draft_page_under_new_type(pool: &Pool) -> i64 {
    let pt = page_type(pool, "Other", &[], &[]).await;
    id(&root(pool, pt, "other").await)
}

#[tokio::test]
async fn revert_cannot_put_a_page_live_without_the_publish_right() {
    let pool = setup().await;
    let admin = superuser(&pool, "admin").await;
    let page = draft_page(&pool).await;
    call(&pool, admin, "publish_page", json!({ "page_id": page })).await.expect("publish");
    call(&pool, admin, "update_page", json!({ "page_id": page, "status": "draft" })).await.expect("unpublish");
    let out = payload(&call(&pool, admin, "list_page_revisions", json!({ "page_id": page })).await.expect("list"));
    let live = out["revisions"]
        .as_array()
        .expect("revisions")
        .iter()
        .find(|r| r["status"] == "published")
        .and_then(|r| r["id"].as_i64())
        .expect("a published revision");

    let (editor, _) = user_with(&pool, "editor", page, &["view", "edit"]).await;
    let refused = call(&pool, editor, "revert_page", json!({ "page_id": page, "revision_id": live })).await;
    assert!(refused.expect_err("needs publish").contains("publish"));
    assert_eq!(page_row(&pool, page).await.status, PageStatus::Draft.as_str(), "nothing written");
}

#[tokio::test]
async fn preview_link_is_signed_for_the_page() {
    std::env::set_var("RCMS_SECRET_KEY", "mcp-lifecycle-test-key");
    let pool = setup().await;
    let page = draft_page(&pool).await;
    let (viewer, _) = user_with(&pool, "viewer", page, &["view"]).await;
    let out = payload(&call(&pool, viewer, "preview_link", json!({ "page_id": page })).await.expect("link"));
    let token = out["token"].as_str().expect("token");
    let tenant = rustango::core::tenant::TenantSlug::new(1, "t".to_owned());
    assert_eq!(rustango_cms::preview_token::verify(&tenant, token, Utc::now().timestamp()), Some(page));
    assert!(out["api_path"].as_str().expect("path").contains(token));
    assert!(out["frontend_url"].is_null(), "no decoupled frontend set");

    let (stranger, _) = user_with(&pool, "stranger", page, &[]).await;
    let refused = call(&pool, stranger, "preview_link", json!({ "page_id": page })).await;
    assert!(refused.expect_err("needs view").contains("view"));
}

#[tokio::test]
async fn set_page_privacy_as_the_admin_does() {
    let pool = setup().await;
    let page = draft_page(&pool).await;
    let restriction = |pool: Pool| async move {
        PageViewRestriction::objects()
            .where_(PageViewRestriction::page_id.eq(page))
            .first(&pool)
            .await
            .expect("q")
    };
    let (viewer, _) = user_with(&pool, "viewer", page, &["view"]).await;
    let refused = call(&pool, viewer, "set_page_privacy", json!({ "page_id": page, "kind": "login" })).await;
    assert!(refused.expect_err("needs edit").contains("edit"));

    // An Editor makes a public page private, and then can't open it or loosen it.
    let (writer, _) = user_with(&pool, "writer", page, &["view", "edit"]).await;
    call(&pool, writer, "set_page_privacy", json!({ "page_id": page, "kind": "groups", "group_ids": [3] })).await.expect("private");
    for change in [json!({ "kind": "none" }), json!({ "kind": "login" }), json!({ "kind": "password", "password": "mine" })] {
        let mut args = change.clone();
        args["page_id"] = json!(page);
        let refused = call(&pool, writer, "set_page_privacy", args).await;
        assert!(refused.expect_err("needs publish").contains("publish"), "{change}");
        assert_eq!(restriction(pool.clone()).await.expect("row").kind, "groups", "{change}");
    }
    restriction(pool.clone()).await.expect("row").delete(&pool).await.expect("public again");

    let (editor, _) = user_with(&pool, "editor", page, &["view", "edit", "publish"]).await;
    let out = call(&pool, editor, "set_page_privacy", json!({ "page_id": page, "kind": "none" })).await.expect("none");
    assert!(out.to_string().contains("no restriction"), "{out}");
    call(&pool, editor, "set_page_privacy", json!({ "page_id": page, "kind": "login" })).await.expect("login");
    assert_eq!(restriction(pool.clone()).await.expect("row").kind, "login");

    let refused = call(&pool, editor, "set_page_privacy", json!({ "page_id": page, "kind": "password" })).await;
    assert!(refused.expect_err("switching to password needs one").contains("password"));
    let refused = call(&pool, editor, "set_page_privacy", json!({ "page_id": page, "kind": "secret" })).await;
    assert!(refused.expect_err("unknown kind").contains("unknown kind"));

    call(&pool, editor, "set_page_privacy", json!({ "page_id": page, "kind": "password", "password": "s3cret" }))
        .await
        .expect("password");
    let row = restriction(pool.clone()).await.expect("row");
    assert_eq!(row.kind, "password");
    assert!(!row.password_hash.is_empty() && row.password_hash != "s3cret", "stored hashed");

    call(&pool, editor, "set_page_privacy", json!({ "page_id": page, "kind": "groups", "group_ids": [3, 4] }))
        .await
        .expect("groups");
    assert_eq!(restriction(pool.clone()).await.expect("row").group_ids, json!([3, 4]));

    call(&pool, editor, "set_page_privacy", json!({ "page_id": page, "kind": "none" })).await.expect("clear");
    assert!(restriction(pool.clone()).await.is_none(), "public again");
}

/// A translation changes what visitors read, so the editor lock holds it
/// back as it does `update_page`.
#[tokio::test]
async fn upsert_translations_waits_for_the_editor_lock() {
    use rustango::sql::FetcherPool as _;
    let pool = setup().await;
    let agent = superuser(&pool, "agent").await;
    let other = superuser(&pool, "other").await;
    let page = draft_page(&pool).await;
    let mut fr = rustango_cms::locale::Locale {
        id: Auto::Unset,
        code: "fr".to_owned(),
        name: "Français".to_owned(),
        is_default: false,
        active: true,
        sort_order: 1,
        created_at: Auto::Unset,
    };
    fr.save(&pool).await.expect("locale");
    let args = json!({ "page_id": page, "locale": "fr", "updates": [{ "field_path": "title", "value": "Accueil" }] });
    let stored = || rustango_cms::translation::Translation::objects().fetch(&pool);

    lock(&pool, page, other).await;
    let err = call(&pool, agent, "upsert_translations", args.clone()).await.expect_err("locked");
    assert!(err.contains("locked by"), "{err}");
    assert!(stored().await.expect("rows").is_empty());

    rustango_cms::lock::acquire(&pool, page, agent, true).await.expect("take over");
    call(&pool, agent, "upsert_translations", args).await.expect("own lock");
    assert_eq!(stored().await.expect("rows").len(), 1);
}
