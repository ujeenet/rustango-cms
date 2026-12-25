//! MCP page-lifecycle tools (#981): move, clone, schedule, list and revert
//! revisions, mint a preview link, set who can view a page. They run the
//! admin's own operations ([`crate::admin::page_lifecycle`] and the edit
//! pipeline) with the admin's permission checks, acting as the key's user.

use rustango::core::Column as _;
use rustango::mcp::{McpContext, McpError};
use rustango::api::openapi::{OpenApiSchema, Schema};
use rustango::sql::FetcherPool as _;
use serde_json::{json, Value};

use crate::admin::page_lifecycle::{self as lifecycle, MoveRefusal, PrivacyDone, PrivacyRefusal, RevertRefusal};
use crate::admin::AdminError;
use crate::page::Page;
use crate::permissions::Action;
use crate::tree_ops::TreeError;

use super::tools_write::{edit_refusal, edit_result, run_page_edit};
use super::{require_actor, require_page_action};

fn invalidator() -> std::sync::Arc<dyn crate::cache_invalidate::PageCacheInvalidator> {
    crate::task_queue::default_invalidator().unwrap_or_else(|| std::sync::Arc::new(crate::cache_invalidate::Noop))
}

fn admin_err(e: AdminError) -> McpError {
    match e {
        AdminError::NotFound(id) => McpError::invalid_params(format!("{id} not found")),
        e => McpError::internal(e.to_string()),
    }
}

fn page_json(page: &Page) -> Value {
    json!({
        "id": page.id.get().copied(),
        "title": page.title,
        "slug": page.slug,
        "url_path": page.url_path,
        "status": page.status,
        "parent_id": page.parent_id,
    })
}

#[derive(serde::Deserialize)]
struct PageOnly {
    page_id: i64,
}

impl OpenApiSchema for PageOnly {
    fn openapi_schema() -> Schema {
        Schema::object().property("page_id", Schema::integer()).required(["page_id"])
    }
}

// ------------------------------------------------------------- move_page

#[derive(serde::Deserialize)]
struct MovePageInput {
    page_id: i64,
    #[serde(default)]
    new_parent_id: Option<i64>,
}

impl OpenApiSchema for MovePageInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("page_id", Schema::integer())
            .property(
                "new_parent_id",
                Schema::integer().description("the page to move it under; omit to make it a root page"),
            )
            .required(["page_id"])
    }
}

rustango::register_mcp_tool!(
    "move_page",
    "Move a page, with everything under it, to another parent (or to the \
     root). The pages' addresses follow; the placement rules of both page \
     types apply. Needs the edit right on the page, and the publish right to \
     move it out from under a private page.",
    MovePageInput,
    |ctx: McpContext, input: MovePageInput| async move {
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::Edit).await?;
        let tenant = ctx.agent.tenant_binding();
        let moved = lifecycle::move_page(&ctx.pool, &tenant, &invalidator(), input.page_id, input.new_parent_id, Some((actor.id, actor.is_superuser)))
            .await
            .map_err(admin_err)?;
        let done = moved.map_err(|r| match r {
            MoveRefusal::ParentMissing(pid) => {
                McpError::invalid_params(format!("page {pid} not found — search_pages finds the new parent"))
            }
            r @ MoveRefusal::LeavesPrivacy => McpError::new(
                crate::mcp::FORBIDDEN,
                format!("action `publish` on page {} denied: {r}", input.page_id),
            ),
            MoveRefusal::Tree(TreeError::CycleAttempt) => {
                McpError::invalid_params("a page can't move under itself or one of its own descendants")
            }
            MoveRefusal::Tree(e @ TreeError::SlugTaken(_)) => McpError::invalid_params(e.to_string()),
            MoveRefusal::Tree(e) => McpError::invalid_params(format!(
                "{e}; list_page_types shows each type's allowed parents and children"
            )),
            MoveRefusal::NotAtRoot { type_name, parents } => McpError::invalid_params(format!(
                "`{type_name}` can't be a root page — move it under a page of type: {}",
                parents.join(", ")
            )),
        })?;
        Ok::<_, McpError>(json!({
            "ok": true,
            "action": "moved",
            "page": page_json(&done.page),
            "old_url_path": done.old_url_path,
        }))
    },
);

// ------------------------------------------------------------ clone_page

rustango::register_mcp_tool!(
    "clone_page",
    "Copy a page as a draft next to it: title gets \" (copy)\", slug \
     \"-copy\"; fields, body, tags and SEO are copied, the schedule is not. \
     Pages under it are not copied. Needs the add right on the page.",
    PageOnly,
    |ctx: McpContext, input: PageOnly| async move {
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::Add).await?;
        let tenant = ctx.agent.tenant_binding();
        let cloned = lifecycle::clone_page(
            &ctx.pool,
            &tenant,
            &invalidator(),
            input.page_id,
            Some(&actor.as_page_edit_actor()),
        )
        .await
        .map_err(admin_err)?;
        Ok::<_, McpError>(json!({
            "ok": true,
            "action": "cloned",
            "source_page_id": input.page_id,
            "page": page_json(&cloned.page),
        }))
    },
);

// --------------------------------------------------------- schedule_page

#[derive(serde::Deserialize)]
struct SchedulePageInput {
    page_id: i64,
    /// Absent keeps the date; `null` or `""` clears it.
    #[serde(default, deserialize_with = "present")]
    go_live_at: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    expire_at: Option<Value>,
}

/// Keep a field given as `null` apart from a missing one: `Some(Null)`.
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    <Value as serde::Deserialize>::deserialize(d).map(Some)
}

impl OpenApiSchema for SchedulePageInput {
    fn openapi_schema() -> Schema {
        let when = |what: &str| {
            Schema::string().description(format!(
                "{what}, RFC 3339 (e.g. 2027-03-01T09:00:00Z); null or \"\" clears it, omit to keep it"
            ))
        };
        Schema::object()
            .property("page_id", Schema::integer())
            .property("go_live_at", when("when the page goes live"))
            .property("expire_at", when("when the page stops being shown"))
            .required(["page_id"])
    }
}

/// `None`: keep; `Some(None)`: clear; `Some(Some(t))`: set.
fn schedule_date(
    name: &str,
    raw: Option<&Value>,
) -> Result<Option<Option<chrono::DateTime<chrono::Utc>>>, McpError> {
    match raw {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(Some(None)),
        Some(Value::String(s)) => chrono::DateTime::parse_from_rfc3339(s.trim())
            .map(|t| Some(Some(t.with_timezone(&chrono::Utc))))
            .map_err(|_| {
                McpError::invalid_params(format!("`{name}` must be an RFC 3339 time like 2027-03-01T09:00:00Z"))
            }),
        Some(_) => Err(McpError::invalid_params(format!("`{name}` must be a string or null"))),
    }
}

rustango::register_mcp_tool!(
    "schedule_page",
    "Set or clear when a page goes live (go_live_at) and when it stops \
     being shown (expire_at). A future go-live date makes the page \
     `scheduled`: it publishes itself then, so this needs the publish right \
     (or a review workflow's approval) as publishing does; clearing it \
     returns a scheduled page to draft. Needs the edit right on the page.",
    SchedulePageInput,
    |ctx: McpContext, input: SchedulePageInput| async move {
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::Edit).await?;
        let go_live = schedule_date("go_live_at", input.go_live_at.as_ref())?;
        let expire = schedule_date("expire_at", input.expire_at.as_ref())?;
        if go_live.is_none() && expire.is_none() {
            return Err(McpError::invalid_params("give go_live_at, expire_at, or both"));
        }
        if let Some(Some(t)) = go_live {
            if t <= chrono::Utc::now() {
                return Err(McpError::invalid_params(
                    "go_live_at is in the past: call publish_page to publish now",
                ));
            }
        }
        let page: Page = Page::objects()
            .where_(Page::id.eq(input.page_id))
            .first(&ctx.pool)
            .await
            .map_err(McpError::from)?
            .ok_or_else(|| McpError::invalid_params(format!("page {} not found", input.page_id)))?;
        let live_from = go_live.unwrap_or(page.go_live_at);
        if let (Some(Some(end)), Some(start)) = (expire, live_from) {
            if end <= start {
                return Err(McpError::invalid_params("expire_at must come after go_live_at"));
            }
        }
        let mut form = crate::page_form::prefill(&ctx.pool, &page).await;
        for (key, value) in [("go_live_at", go_live), ("expire_at", expire)] {
            match value {
                None => {}
                Some(None) => {
                    form.remove(key);
                }
                Some(Some(t)) => {
                    form.insert(key.to_owned(), t.format("%Y-%m-%dT%H:%M:%SZ").to_string());
                }
            }
        }
        let outcome = run_page_edit(&ctx, &actor, input.page_id, &form).await?;
        let mut out = edit_result(&outcome, "scheduled");
        if let Some(obj) = out.as_object_mut() {
            obj.insert("go_live_at".to_owned(), json!(outcome.page.go_live_at));
            obj.insert("expire_at".to_owned(), json!(outcome.page.expire_at));
        }
        Ok::<_, McpError>(out)
    },
);

// --------------------------------------------------- list_page_revisions

#[derive(serde::Deserialize)]
struct ListRevisionsInput {
    page_id: i64,
    #[serde(default)]
    limit: Option<i64>,
    #[serde(default)]
    before_sequence: Option<i32>,
}

impl OpenApiSchema for ListRevisionsInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("page_id", Schema::integer())
            .property("limit", Schema::integer().description("newest first; default 20, at most 100"))
            .property(
                "before_sequence",
                Schema::integer().description("only revisions older than this sequence, to page back"),
            )
            .required(["page_id"])
    }
}

rustango::register_mcp_tool!(
    "list_page_revisions",
    "List a page's saved revisions, newest first: id, sequence, when, who, \
     and the title and status each one holds. Pass a revision's id to \
     revert_page. Needs the view right on the page.",
    ListRevisionsInput,
    |ctx: McpContext, input: ListRevisionsInput| async move {
        use crate::revision::Revision;
        use rustango::tenancy::auth::User;
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::View).await?;
        let limit = input.limit.unwrap_or(20).clamp(1, 100);
        let mut qs = Revision::objects().where_(Revision::page_id.eq(input.page_id));
        if let Some(before) = input.before_sequence {
            qs = qs.where_(Revision::sequence.lt(before));
        }
        let revs: Vec<Revision> = qs
            .order_by(&[("sequence", true)])
            .limit(limit)
            .fetch(&ctx.pool)
            .await
            .map_err(McpError::from)?;
        let mut author_ids: Vec<i64> = revs.iter().filter_map(|r| r.created_by).collect();
        author_ids.sort_unstable();
        author_ids.dedup();
        let authors: std::collections::HashMap<i64, String> = if author_ids.is_empty() {
            std::collections::HashMap::new()
        } else {
            User::objects()
                .where_(User::id.is_in(author_ids))
                .fetch(&ctx.pool)
                .await
                .map_err(McpError::from)?
                .into_iter()
                .filter_map(|u| u.id.get().copied().map(|id| (id, u.username)))
                .collect()
        };
        let rows: Vec<Value> = revs
            .iter()
            .map(|r| {
                json!({
                    "id": r.id.get().copied(),
                    "sequence": r.sequence,
                    "created_at": r.created_at.get().copied(),
                    "author": r.created_by.and_then(|id| authors.get(&id).cloned()),
                    "title": r.snapshot.get("title"),
                    "status": r.snapshot.get("status"),
                })
            })
            .collect();
        Ok::<_, McpError>(json!({ "page_id": input.page_id, "revisions": rows }))
    },
);

// ----------------------------------------------------------- revert_page

#[derive(serde::Deserialize)]
struct RevertInput {
    page_id: i64,
    revision_id: i64,
}

impl OpenApiSchema for RevertInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("page_id", Schema::integer())
            .property("revision_id", Schema::integer().description("an id from list_page_revisions"))
            .required(["page_id", "revision_id"])
    }
}

rustango::register_mcp_tool!(
    "revert_page",
    "Restore a page's title, body, tags, categories, SEO, status and \
     schedule from one of its revisions; the revert is saved as a new \
     revision. `content_restored` is false for a revision too old to hold \
     the body, which then stays. Address, place in the tree and \
     translations stay. Refused like a save: under review, locked by \
     another editor, or putting the page live without the publish right. \
     Needs the edit right on the page.",
    RevertInput,
    |ctx: McpContext, input: RevertInput| async move {
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::Edit).await?;
        let tenant = ctx.agent.tenant_binding();
        let reverted = lifecycle::revert_page(
            &ctx.pool,
            &tenant,
            &invalidator(),
            input.page_id,
            input.revision_id,
            Some(&actor.as_page_edit_actor()),
        )
        .await
        .map_err(|e| match e {
            AdminError::NotFound(id) if id == input.revision_id => McpError::invalid_params(format!(
                "page {} has no revision {id} — list_page_revisions shows its revisions",
                input.page_id
            )),
            e => admin_err(e),
        })?;
        let done = reverted.map_err(|r| match r {
            RevertRefusal::Snapshot(e) => McpError::internal(format!("revision snapshot could not be decoded: {e}")),
            RevertRefusal::Policy(r) => edit_refusal(r, input.page_id),
        })?;
        Ok::<_, McpError>(json!({
            "ok": true,
            "action": "reverted",
            "revision_sequence": done.sequence,
            "content_restored": done.content_restored,
            "page": page_json(&done.page),
        }))
    },
);

// ---------------------------------------------------------- preview_link

rustango::register_mcp_tool!(
    "preview_link",
    "Mint a signed link to a page's current draft, valid for an hour: \
     `api_path` serves it from the headless API, `frontend_url` opens it on \
     the site's decoupled frontend when one is set. Anyone holding the \
     link can read the draft until it expires. Needs the view right on \
     the page.",
    PageOnly,
    |ctx: McpContext, input: PageOnly| async move {
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::View).await?;
        let tenant = ctx.agent.tenant_binding();
        let link = lifecycle::preview_link(&ctx.pool, &tenant, input.page_id).await.map_err(admin_err)?;
        let expires = chrono::DateTime::from_timestamp(link.expires_at, 0);
        Ok::<_, McpError>(json!({
            "page_id": input.page_id,
            "token": link.token,
            "expires_at": expires,
            "api_path": link.api_path,
            "frontend_url": link.frontend_url,
        }))
    },
);

// ------------------------------------------------------ set_page_privacy

#[derive(serde::Deserialize)]
struct PrivacyInput {
    page_id: i64,
    kind: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    group_ids: Vec<i64>,
    #[serde(default)]
    codenames: Vec<String>,
}

impl OpenApiSchema for PrivacyInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("page_id", Schema::integer())
            .property(
                "kind",
                Schema::string().description(
                    "none (public) | login (signed-in people) | groups (members of the roles in \
                     group_ids) | permission (holders of a codename in codenames) | password",
                ),
            )
            .property(
                "password",
                Schema::string().description("for kind=password; blank keeps the current password"),
            )
            .property("group_ids", Schema::array_of(Schema::integer()).description("role ids, for kind=groups"))
            .property(
                "codenames",
                Schema::array_of(Schema::string()).description("permission codenames, for kind=permission"),
            )
            .required(["page_id", "kind"])
    }
}

rustango::register_mcp_tool!(
    "set_page_privacy",
    "Set who can view a page and the pages under it: everyone (`none`), \
     signed-in people, members of chosen roles, holders of chosen \
     permissions, or people with a password. Replaces the page's own \
     restriction. Needs the edit right on the page, and the publish right \
     once the page is private.",
    PrivacyInput,
    |ctx: McpContext, input: PrivacyInput| async move {
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::Edit).await?;
        let done = lifecycle::set_privacy(
            &ctx.pool,
            input.page_id,
            lifecycle::PrivacyInput {
                kind: input.kind.trim(),
                password: &input.password,
                group_ids: input.group_ids,
                codenames: input.codenames,
            },
            Some((actor.id, actor.is_superuser)),
        )
        .await
        .map_err(admin_err)?
        .map_err(|r| match r {
            PrivacyRefusal::UnknownKind(kind) => McpError::invalid_params(format!(
                "unknown kind `{kind}` — use none, login, groups, permission or password"
            )),
            PrivacyRefusal::PublishRequired => McpError::new(
                crate::mcp::FORBIDDEN,
                format!(
                    "action `publish` on page {} denied: the page is private, and only people who can publish it \
                     can change who sees it",
                    input.page_id
                ),
            ),
            PrivacyRefusal::PasswordRequiredToSwitch | PrivacyRefusal::PasswordRequired => {
                McpError::invalid_params("kind=password needs a `password`")
            }
        })?;
        if !matches!(done, PrivacyDone::NothingToRemove) {
            let tenant = ctx.agent.tenant_binding();
            crate::cache_invalidate::purge_page_and_below(&ctx.pool, invalidator(), tenant, input.page_id).await;
        }
        let (restriction, note) = match done {
            PrivacyDone::Removed => ("none", "restriction removed: the page is public"),
            PrivacyDone::NothingToRemove => ("none", "the page had no restriction of its own"),
            PrivacyDone::Set(kind) => (kind.as_str(), "restriction set"),
        };
        Ok::<_, McpError>(json!({
            "ok": true,
            "page_id": input.page_id,
            "restriction": restriction,
            "note": note,
        }))
    },
);
