//! #983 — an agent manages the media library with MCP tools: edits an
//! item, replaces its file in place, finds unused items, deletes one, and
//! creates or changes collections; refused for an item in use, a
//! collection the user cannot edit, and a replacement of another kind.
#![cfg(feature = "sqlite")]

use chrono::Utc;
use rustango::core::Column as _;
use rustango::mcp::{call_tool, CancelToken, McpAgent, McpContext, ProgressReporter};
use rustango::sql::{Auto, Pool};
use rustango::tenancy::auth::User;
use rustango::tenancy::permissions::{Role, RolePermission, UserRole};
use serde_json::{json, Value};

use rustango_cms::media::{Media, MediaCollection};
use rustango_cms::page::{Page, PageStatus};
use rustango_cms::page_type_model::PageType;
use rustango_cms::permissions::CollectionPermission;

/// 1×1 PNGs of different colours.
const PNG_A: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=";
const PNG_B: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

fn memory_storage() {
    use rustango::storage::{InMemoryStorage, StorageRegistry};
    // Once per test binary; later calls are no-ops.
    rustango_cms::media_storage::install(
        StorageRegistry::new()
            .set("media", std::sync::Arc::new(InMemoryStorage::default()))
            .with_default("media"),
    );
}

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

/// Grant `actions` on `collection` to `uid`'s role.
async fn collection_grant(pool: &Pool, uid: i64, collection: i64, actions: &[&str]) {
    let role_id = UserRole::objects()
        .where_(UserRole::user_id.eq(uid))
        .first(pool)
        .await
        .expect("q")
        .expect("membership")
        .role_id;
    for action in actions {
        let mut g = CollectionPermission {
            id: Auto::Unset,
            collection_id: collection,
            role_id,
            permission: (*action).to_owned(),
            created_at: Auto::Unset,
        };
        g.save(pool).await.expect("collection grant");
    }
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

async fn upload(pool: &Pool, uid: i64, name: &str, b64: &str, collection: Option<i64>) -> i64 {
    let mut args = json!({ "filename": name, "content_base64": b64 });
    if let Some(c) = collection {
        args["collection_id"] = json!(c);
    }
    let out = call(pool, uid, "upload_media", args).await.expect("upload");
    out["media"]["id"].as_i64().expect("media id")
}

async fn collection(pool: &Pool, uid: i64, name: &str, parent: Option<i64>) -> i64 {
    let mut args = json!({ "name": name });
    if let Some(p) = parent {
        args["parent_id"] = json!(p);
    }
    let out = call(pool, uid, "upsert_collection", args).await.expect("collection");
    out["collection"]["id"].as_i64().expect("collection id")
}

async fn media_row(pool: &Pool, id: i64) -> Option<Media> {
    Media::objects().where_(Media::id.eq(id)).first(pool).await.expect("q")
}

#[tokio::test]
async fn edit_replace_find_unused_and_delete() {
    memory_storage();
    let pool = setup().await;
    let admin = superuser(&pool, "admin").await;
    let editor = user_with(&pool, "editor", &["cms_media.view", "cms_media.edit", "cms_media.delete"]).await;
    let photo = upload(&pool, admin, "photo.png", PNG_A, None).await;
    let spare = upload(&pool, admin, "spare.pdf", "JVBERi0xLjQK", None).await;

    let out = call(
        &pool,
        editor,
        "update_media",
        json!({ "media_id": photo, "title": "Team photo", "alt_text": "The team", "focal_point_x": 0.25, "focal_point_y": 2.0 }),
    )
    .await
    .expect("update");
    assert_eq!(out["crops_regenerated"], true);
    let m = media_row(&pool, photo).await.expect("row");
    assert_eq!((m.title.as_str(), m.alt_text.as_str()), ("Team photo", "The team"));
    assert_eq!((m.focal_point_x, m.focal_point_y), (Some(0.25), Some(1.0)), "focal point clamped");
    let focal_doc = call(&pool, editor, "update_media", json!({ "media_id": spare, "focal_point_x": 0.5, "focal_point_y": 0.5 })).await;
    assert!(focal_doc.expect_err("documents have no focal point").contains("only images"));

    let before = m.content_hash.clone();
    call(&pool, editor, "replace_media", json!({ "media_id": photo, "filename": "photo2.png", "content_base64": PNG_B }))
        .await
        .expect("replace");
    let m = media_row(&pool, photo).await.expect("same id");
    assert_ne!(m.content_hash, before, "new file");
    assert_eq!(m.title, "Team photo", "title kept");
    let wrong = call(&pool, editor, "replace_media", json!({ "media_id": photo, "filename": "x.pdf", "content_base64": "JVBERi0xLjQK" })).await;
    assert!(wrong.expect_err("an image stays an image").contains("kind"));

    // A page shows the photo: it is in use, the PDF is not.
    let page = page_at(&pool, "about", PageStatus::Draft).await;
    let mut p = Page::objects().where_(Page::id.eq(page)).first(&pool).await.expect("q").expect("page");
    p.og_image_media_id = Some(photo);
    p.save(&pool).await.expect("use the photo");

    let out = call(&pool, editor, "list_unused_media", json!({})).await.expect("unused");
    let unused: Vec<i64> = out["unused"].as_array().expect("list").iter().filter_map(|m| m["id"].as_i64()).collect();
    assert_eq!(unused, vec![spare], "{out}");

    let refused = call(&pool, editor, "delete_media", json!({ "media_id": photo })).await;
    let msg = refused.expect_err("in use");
    assert!(msg.contains("in use") && msg.contains("/about"), "names where: {msg}");
    assert!(media_row(&pool, photo).await.is_some(), "kept when refused");
    call(&pool, editor, "delete_media", json!({ "media_id": photo, "force": true })).await.expect("forced");
    assert!(media_row(&pool, photo).await.is_none());
    call(&pool, editor, "delete_media", json!({ "media_id": spare })).await.expect("unused item");

    let viewer = user_with(&pool, "viewer", &["cms_media.view"]).await;
    let other = upload(&pool, admin, "other.png", PNG_A, None).await;
    assert!(call(&pool, viewer, "update_media", json!({ "media_id": other, "title": "x" })).await.is_err());
    assert!(call(&pool, viewer, "delete_media", json!({ "media_id": other })).await.is_err());
}

#[tokio::test]
async fn collection_rights_decide() {
    memory_storage();
    let pool = setup().await;
    let admin = superuser(&pool, "admin").await;
    let team = collection(&pool, admin, "Team", None).await;
    let other = collection(&pool, admin, "Other", None).await;
    let in_team = upload(&pool, admin, "a.png", PNG_A, Some(team)).await;
    let in_other = upload(&pool, admin, "b.png", PNG_B, Some(other)).await;

    // No media codenames: only the Team collection's own grants.
    let member = user_with(&pool, "member", &[]).await;
    collection_grant(&pool, member, team, &["add", "edit", "delete"]).await;

    call(&pool, member, "update_media", json!({ "media_id": in_team, "title": "Ours" }))
        .await
        .expect("item in a collection the user may edit");
    let refused = call(&pool, member, "update_media", json!({ "media_id": in_other, "title": "Theirs" })).await;
    assert!(refused.expect_err("other collection").contains(&format!("collection {other}")));
    let refused = call(&pool, member, "update_media", json!({ "media_id": in_team, "collection_id": other })).await;
    assert!(refused.is_err(), "can't move an item into a collection without the add right there");
    let refused = call(&pool, member, "replace_media", json!({ "media_id": in_other, "filename": "c.png", "content_base64": PNG_A })).await;
    assert!(refused.is_err(), "replacing needs the right on the item's collection");

    let refused = call(&pool, member, "upsert_collection", json!({ "id": other, "name": "Mine" })).await;
    assert!(refused.expect_err("a collection the user cannot edit").contains(&format!("collection {other}")));
    assert_eq!(
        MediaCollection::objects().where_(MediaCollection::id.eq(other)).first(&pool).await.expect("q").expect("row").name,
        "Other"
    );
    call(&pool, member, "upsert_collection", json!({ "id": team, "name": "Our team" })).await.expect("rename own");
    let sub = collection(&pool, member, "Portraits", Some(team)).await;
    let top = call(&pool, member, "upsert_collection", json!({ "name": "Top" })).await;
    assert!(top.is_err(), "a top-level collection needs cms_media_collection.add");

    let cycle = call(&pool, admin, "upsert_collection", json!({ "id": team, "parent_id": sub })).await;
    assert!(cycle.expect_err("under its own subtree").contains("subtree"));
    let own = call(&pool, admin, "upsert_collection", json!({ "id": team, "parent_id": team })).await;
    assert!(own.expect_err("own parent").contains("own parent"));

    // A collection grant deletes unused items, but forcing needs cms_media.delete.
    let page = page_at(&pool, "home", PageStatus::Draft).await;
    let mut p = Page::objects().where_(Page::id.eq(page)).first(&pool).await.expect("q").expect("page");
    p.og_image_media_id = Some(in_team);
    p.save(&pool).await.expect("use it");
    let forced = call(&pool, member, "delete_media", json!({ "media_id": in_team, "force": true })).await;
    assert!(forced.expect_err("force needs the codename").contains("cms_media.delete"));
    p.og_image_media_id = None;
    p.save(&pool).await.expect("stop using it");
    call(&pool, member, "delete_media", json!({ "media_id": in_team })).await.expect("unused, own collection");
}
