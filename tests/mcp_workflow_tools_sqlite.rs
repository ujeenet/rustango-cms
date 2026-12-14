//! #980 — an agent takes a page on a review-workflow type from draft to
//! live with MCP tools alone, and is refused, with the reason, where the
//! admin would refuse its user.
#![cfg(feature = "sqlite")]

use chrono::Utc;
use rustango::core::Column as _;
use rustango::mcp::{call_tool, CancelToken, McpAgent, McpContext, ProgressReporter};
use rustango::sql::{Auto, Pool};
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
        workflow: "legal".to_owned(),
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

async fn status_of(pool: &Pool, id: i64) -> String {
    Page::objects()
        .where_(Page::id.eq(id))
        .first(pool)
        .await
        .expect("query")
        .expect("page")
        .status
}


/// Workflow `legal` with one step decided by role `legal`; returns the
/// role id.
async fn legal_workflow(pool: &Pool) -> i64 {
    let mut role = Role { id: Auto::Unset, name: "legal".to_owned(), description: String::new(), data: json!({}) };
    role.save(pool).await.expect("role");
    let rid = role.id.get().copied().expect("role id");
    let mut wf = rustango_cms::workflow::Workflow {
        id: Auto::Unset,
        name: "legal".to_owned(),
        description: String::new(),
        active: true,
        require_reapproval_on_edit: false,
        created_at: Auto::Unset,
        updated_at: Auto::Unset,
    };
    wf.save(pool).await.expect("workflow");
    let mut task = rustango_cms::workflow::WorkflowTask {
        id: Auto::Unset,
        workflow_id: wf.id.get().copied().expect("wf id"),
        name: "Legal review".to_owned(),
        role_id: rid,
        sort_order: 0,
        kind: "group_approval".to_owned(),
        webhook_url: String::new(),
    };
    task.save(pool).await.expect("task");
    rid
}

async fn join(pool: &Pool, uid: i64, rid: i64) {
    let mut ur = UserRole { id: Auto::Unset, user_id: uid, role_id: rid };
    ur.save(pool).await.expect("membership");
}

fn text(out: &Value) -> String {
    out.to_string()
}

#[tokio::test]
async fn draft_to_live_through_review_with_mcp_tools_only() {
    let pool = setup().await;
    let page = draft_page(&pool).await;
    let legal = legal_workflow(&pool).await;
    let editor = user_with(&pool, "editor", page, &["view", "edit"]).await;
    let reviewer = user_with(&pool, "reviewer", page, &["view"]).await;
    join(&pool, reviewer, legal).await;

    let out = call(&pool, editor, "submit_for_review", json!({ "page_id": page })).await.expect("submit");
    assert!(text(&out).contains("submitted"), "{out}");
    let again = call(&pool, editor, "submit_for_review", json!({ "page_id": page })).await;
    assert!(again.expect_err("one review at a time").contains("already under review"));

    let seen = call(&pool, reviewer, "get_page", json!({ "page_id": page, "include_body": false }))
        .await
        .expect("get_page");
    let seen = text(&seen).replace('\\', "");
    assert!(seen.contains("Legal review"), "current step shown: {seen}");
    assert!(seen.contains(r#""can_decide":true"#), "reviewer may decide: {seen}");

    let refused = call(&pool, editor, "approve_review", json!({ "page_id": page })).await;
    assert!(refused.expect_err("editor is not a reviewer").contains("role"));

    let no_reason = call(&pool, reviewer, "reject_review", json!({ "page_id": page })).await;
    assert!(no_reason.expect_err("rejection needs a comment").contains("comment"));
    let out = call(&pool, reviewer, "reject_review", json!({ "page_id": page, "comment": "Fix the terms" }))
        .await
        .expect("reject");
    assert!(text(&out).contains("rejected"), "{out}");
    assert_eq!(status_of(&pool, page).await, "draft");

    call(&pool, editor, "submit_for_review", json!({ "page_id": page })).await.expect("resubmit");
    let out = call(&pool, reviewer, "approve_review", json!({ "page_id": page, "comment": "ok" }))
        .await
        .expect("approve");
    assert!(text(&out).contains("published"), "{out}");
    assert_eq!(status_of(&pool, page).await, "published");
}

#[tokio::test]
async fn cancel_and_the_rights_each_tool_needs() {
    let pool = setup().await;
    let page = draft_page(&pool).await;
    legal_workflow(&pool).await;
    let editor = user_with(&pool, "editor", page, &["view", "edit"]).await;
    let viewer = user_with(&pool, "viewer", page, &["view"]).await;

    let refused = call(&pool, viewer, "submit_for_review", json!({ "page_id": page })).await;
    assert!(refused.is_err(), "submitting needs the edit right");
    let none = call(&pool, editor, "cancel_review", json!({ "page_id": page })).await;
    assert!(none.expect_err("nothing to cancel").contains("not under review"));

    call(&pool, editor, "submit_for_review", json!({ "page_id": page })).await.expect("submit");
    let refused = call(&pool, viewer, "cancel_review", json!({ "page_id": page })).await;
    assert!(refused.is_err(), "cancelling needs the edit right");
    let out = call(&pool, editor, "cancel_review", json!({ "page_id": page })).await.expect("cancel");
    assert!(text(&out).contains("cancelled"), "{out}");
    assert_eq!(status_of(&pool, page).await, "draft");
}
