//! MCP review-workflow tools (#980): submit a page for review, approve or
//! reject its current step, cancel the review. They run the admin's own
//! transitions ([`crate::admin::workflow_actions`]) as the key's owner,
//! so the rules, page log and reviewer mail match the admin.

use rustango::core::Column as _;
use rustango::mcp::{McpContext, McpError};
use rustango::api::openapi::{OpenApiSchema, Schema};
use rustango::sql::FetcherPool as _;
use serde_json::{json, Value};

use crate::admin::workflow_actions::{
    self as wf, WorkflowActor, WorkflowDone, WorkflowEnv, WorkflowRefusal,
};
use crate::permissions::Action;

use super::{require_actor, require_page_action, ToolActor, FORBIDDEN};

#[derive(serde::Deserialize)]
struct PageOnly {
    page_id: i64,
}

impl OpenApiSchema for PageOnly {
    fn openapi_schema() -> Schema {
        Schema::object().property("page_id", Schema::integer()).required(["page_id"])
    }
}

#[derive(serde::Deserialize)]
struct Decision {
    page_id: i64,
    #[serde(default)]
    comment: String,
    #[serde(default)]
    task_id: Option<i64>,
}

impl OpenApiSchema for Decision {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("page_id", Schema::integer())
            .property("comment", Schema::string())
            .property(
                "task_id",
                Schema::integer().description(
                    "the step being decided, as get_page's `workflow.current_task_id` \
                     shows it; refused if the review has moved on",
                ),
            )
            .required(["page_id"])
    }
}

/// One transition, as a tool asks for it.
enum Op {
    Submit,
    Approve { comment: String, task_id: Option<i64> },
    Reject { comment: String, task_id: Option<i64> },
    Cancel,
}

/// Run one transition with the process-wide cache invalidator and mailer,
/// so an agent's approval purges the live page and mails reviewers as the
/// admin's does.
async fn run(ctx: &McpContext, actor: &ToolActor, page_id: i64, op: Op) -> Result<Value, McpError> {
    let invalidator: std::sync::Arc<dyn crate::cache_invalidate::PageCacheInvalidator> =
        crate::task_queue::default_invalidator()
            .unwrap_or_else(|| std::sync::Arc::new(crate::cache_invalidate::Noop));
    let mailer = crate::task_queue::default_mailer();
    let tenant = ctx.agent.tenant_binding();
    let env = WorkflowEnv {
        pool: &ctx.pool,
        tenant: &tenant,
        invalidator: &invalidator,
        mailer: mailer.as_ref().map(|(m, _)| m.as_ref()),
        mailer_from: mailer.as_ref().map_or("", |(_, from)| from.as_str()),
    };
    let who = WorkflowActor { id: actor.id, username: &actor.username, is_superuser: actor.is_superuser };
    let outcome = match op {
        Op::Submit => wf::submit(&env, &who, page_id).await,
        Op::Approve { comment, task_id } => wf::approve(&env, &who, page_id, &comment, task_id).await,
        Op::Reject { comment, task_id } => wf::reject(&env, &who, page_id, &comment, task_id).await,
        Op::Cancel => wf::cancel(&env, &who, page_id).await,
    }
    .map_err(|e| McpError::internal(e.to_string()))?;
    let done = outcome.map_err(|r| refusal(r, page_id))?;
    let (action, note) = match done {
        WorkflowDone::Submitted { first_task } => {
            ("submitted", format!("waiting on step “{first_task}”"))
        }
        WorkflowDone::Advanced { task, next_task } => {
            ("approved", format!("approved “{task}”; now waiting on step “{next_task}”"))
        }
        WorkflowDone::Finished { task } => {
            ("published", format!("approved “{task}”, the last step: the page is live"))
        }
        WorkflowDone::Applied { task, status } => {
            ("approved", format!("approved “{task}”, the last step: the change is applied and the page is now {status}"))
        }
        WorkflowDone::NotApplied { task, reason } => {
            return Err(McpError::internal(format!(
                "approved “{task}”, but the held change could not be applied and the page is as it was. {reason}"
            )));
        }
        WorkflowDone::PublishDenied { task } => (
            "approved",
            format!("every step passed, the last being “{task}”, but this user may not publish: the page is not live"),
        ),
        WorkflowDone::Rejected { task } => {
            ("rejected", format!("rejected at step “{task}”: the page went back to its author"))
        }
        WorkflowDone::Cancelled => ("cancelled", "review cancelled".to_owned()),
    };
    Ok(json!({ "ok": true, "action": action, "page_id": page_id, "note": note }))
}

fn refusal(r: WorkflowRefusal, page_id: i64) -> McpError {
    match r {
        WorkflowRefusal::PageTypeMissing => McpError::internal(format!("page {page_id} has no page type row")),
        WorkflowRefusal::NotBound => McpError::invalid_params(
            "this page's type has no review workflow: publish it with publish_page",
        ),
        WorkflowRefusal::WorkflowMissing { slug } => McpError::invalid_params(format!(
            "workflow `{slug}` is missing or inactive — a person must enable it in the admin"
        )),
        WorkflowRefusal::NoSteps => McpError::invalid_params(
            "the workflow has no review steps yet — a person must add one in the admin",
        ),
        WorkflowRefusal::AlreadyInReview => McpError::invalid_params(format!("page {page_id} is already under review")),
        WorkflowRefusal::NoActiveReview => McpError::invalid_params(format!("page {page_id} is not under review")),
        WorkflowRefusal::NoCurrentTask => McpError::invalid_params("the review has no current step"),
        WorkflowRefusal::NotInRole { task, .. } => McpError::new(
            FORBIDDEN,
            format!("only members of step “{task}”'s role can decide it, and this key's user is not one"),
        ),
        WorkflowRefusal::AlreadyDecided => McpError::invalid_params(
            "that step was already decided — read get_page for the current step",
        ),
        WorkflowRefusal::CommentRequired => McpError::invalid_params(
            "say what should change in `comment`: the author sees it in the review history",
        ),
    }
}

rustango::register_mcp_tool!(
    "submit_for_review",
    "Submit a page for review on its type's workflow, the way to put a page \
     live when publish_page says its type goes live through review. Needs \
     the edit right on the page. Reviewers of the first step are notified.",
    PageOnly,
    |ctx: McpContext, input: PageOnly| async move {
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::Edit).await?;
        run(&ctx, &actor, input.page_id, Op::Submit).await
    },
);

rustango::register_mcp_tool!(
    "approve_review",
    "Approve the current review step of a page. Only members of that step's \
     role (or a superuser) may. Approving the last step publishes the page.",
    Decision,
    |ctx: McpContext, input: Decision| async move {
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::View).await?;
        run(&ctx, &actor, input.page_id, Op::Approve { comment: input.comment, task_id: input.task_id }).await
    },
);

rustango::register_mcp_tool!(
    "reject_review",
    "Reject the current review step of a page and send it back to its author. \
     Only members of that step's role (or a superuser) may; `comment` is \
     required and says what should change.",
    Decision,
    |ctx: McpContext, input: Decision| async move {
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::View).await?;
        run(&ctx, &actor, input.page_id, Op::Reject { comment: input.comment, task_id: input.task_id }).await
    },
);

rustango::register_mcp_tool!(
    "cancel_review",
    "Cancel a page's open review; the page stays a draft. Needs the edit \
     right on the page.",
    PageOnly,
    |ctx: McpContext, input: PageOnly| async move {
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::Edit).await?;
        run(&ctx, &actor, input.page_id, Op::Cancel).await
    },
);

/// The page's review state for `get_page`: `None` when no review was ever
/// started. `can_decide` says whether `actor` may approve or reject the
/// current step.
pub(super) async fn review_state(
    pool: &rustango::sql::Pool,
    actor: &ToolActor,
    page_id: i64,
) -> Result<Option<Value>, McpError> {
    let Some(state) = crate::workflow::active_state_for_page(pool, page_id).await.map_err(McpError::from)? else {
        return Ok(None);
    };
    let tasks = crate::workflow::tasks_for(pool, state.workflow_id).await.map_err(McpError::from)?;
    let current = state
        .current_task_id
        .and_then(|tid| tasks.iter().find(|t| t.id.get().copied() == Some(tid)));
    let (role, can_decide) = match current {
        Some(t) => {
            let role = rustango::auth::permissions::Role::objects()
                .where_(rustango::auth::permissions::Role::id.eq(t.role_id))
                .first(pool)
                .await
                .map_err(McpError::from)?
                .map(|r| r.name);
            let member = actor.is_superuser
                || !rustango::auth::permissions::UserRole::objects()
                    .where_(rustango::auth::permissions::UserRole::user_id.eq(actor.id))
                    .where_(rustango::auth::permissions::UserRole::role_id.eq(t.role_id))
                    .fetch(pool)
                    .await
                    .map_err(McpError::from)?
                    .is_empty();
            (role, member)
        }
        None => (None, false),
    };
    let workflow = crate::workflow::Workflow::objects()
        .where_(crate::workflow::Workflow::id.eq(state.workflow_id))
        .first(pool)
        .await
        .map_err(McpError::from)?
        .map(|w| w.name);
    Ok(Some(json!({
        "workflow": workflow,
        "status": state.status,
        "current_task_id": state.current_task_id,
        "current_step": current.map(|t| t.name.clone()),
        "reviewer_role": role,
        "can_decide": can_decide,
    })))
}
