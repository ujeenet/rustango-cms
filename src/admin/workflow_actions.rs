//! Review-workflow transitions — submit, approve, reject, cancel — shared
//! by the admin's `/pages/{id}/workflow/*` handlers and the MCP tools
//! (#980), so both apply the same rules, permissions, page log entries
//! and reviewer mail. The callers only render the outcome.

use crate::log_err::LogErr as _;
use rustango::core::Column as _;

use super::handlers::{apply_held_translations, apply_page_edit, notify_workflow, user_is_in_role, WorkflowRecipients};
use super::AdminError;
use crate::page::Page;
use crate::page_type_model::PageType;

/// Where a transition runs: the tenant's pool and the services a publish
/// on workflow completion needs.
pub(crate) struct WorkflowEnv<'a> {
    pub pool: &'a rustango::sql::Pool,
    pub tenant: &'a rustango::core::tenant::TenantSlug,
    pub invalidator: &'a std::sync::Arc<dyn crate::cache_invalidate::PageCacheInvalidator>,
    pub mailer: Option<&'a dyn rustango::email::Mailer>,
    pub mailer_from: &'a str,
}

/// Who acts.
pub(crate) struct WorkflowActor<'a> {
    pub id: i64,
    pub username: &'a str,
    pub is_superuser: bool,
}

/// A transition refused for a policy reason; nothing was written.
pub(crate) enum WorkflowRefusal {
    PageTypeMissing,
    NotBound,
    WorkflowMissing { slug: String },
    NoSteps,
    AlreadyInReview,
    NoActiveReview,
    NoCurrentTask,
    /// The actor isn't in the current step's role; `approving` tells an
    /// approval from a rejection.
    NotInRole { task: String, approving: bool },
    /// The step was decided already, or the caller named a step that is
    /// no longer current.
    AlreadyDecided,
    CommentRequired,
}

/// What a transition did.
pub(crate) enum WorkflowDone {
    Submitted { first_task: String },
    Advanced { task: String, next_task: String },
    /// The last step was approved and the page published.
    Finished { task: String },
    /// The last step was approved, and the change held for it took the page
    /// out of Published.
    Applied { task: String, status: String },
    /// The last step was approved, but the change held for it could not be
    /// saved. The page is unchanged; `reason` may be empty.
    NotApplied { task: String, reason: String },
    /// Every step passed by itself, but the submitter may not publish: the
    /// page stays as it was.
    PublishDenied { task: String },
    Rejected { task: String },
    Cancelled,
}

type Outcome = Result<Result<WorkflowDone, WorkflowRefusal>, AdminError>;

async fn page_title(pool: &rustango::sql::Pool, id: i64) -> String {
    Page::objects()
        .where_(Page::id.eq(id))
        .first(pool)
        .await
        .ok()
        .flatten()
        .map_or_else(|| format!("page #{id}"), |p| p.title)
}

async fn workflow_name(pool: &rustango::sql::Pool, workflow_id: i64) -> String {
    crate::workflow::Workflow::objects()
        .where_(crate::workflow::Workflow::id.eq(workflow_id))
        .first(pool)
        .await
        .ok()
        .flatten()
        .map_or_else(|| "Workflow".to_owned(), |w| w.name)
}

/// Start a review cycle on the page's type's workflow.
pub(crate) async fn submit(env: &WorkflowEnv<'_>, actor: &WorkflowActor<'_>, id: i64) -> Outcome {
    let pool = env.pool;
    let page = Page::objects()
        .where_(Page::id.eq(id))
        .first(pool)
        .await?
        .ok_or(AdminError::NotFound(id))?;
    let Some(pt) = PageType::objects()
        .where_(PageType::id.eq(page.page_type_id))
        .first(pool)
        .await?
    else {
        return Ok(Err(WorkflowRefusal::PageTypeMissing));
    };
    let Some(slug) = pt.workflow_name() else {
        return Ok(Err(WorkflowRefusal::NotBound));
    };
    let Some(workflow) = crate::workflow::find_by_name(pool, &slug).await? else {
        return Ok(Err(WorkflowRefusal::WorkflowMissing { slug }));
    };
    let tasks = crate::workflow::tasks_for(pool, workflow.id.get().copied().unwrap_or_default()).await?;
    let Some(first) = tasks.first() else {
        return Ok(Err(WorkflowRefusal::NoSteps));
    };
    // Only an in-progress review blocks. A `needs_changes` row means the
    // prior cycle was rejected; resubmitting keeps it as history and
    // starts a fresh cycle.
    if let Some(active) = crate::workflow::active_state_for_page(pool, id).await? {
        if active.status == crate::workflow::WorkflowStatus::InProgress.as_str() {
            return Ok(Err(WorkflowRefusal::AlreadyInReview));
        }
    }
    let state = crate::workflow::submit_for_review(pool, id, &workflow, &tasks, actor.id).await?;
    // Automatic steps are already behind: a person waits at this one.
    let waiting = state.current_task_id.and_then(|tid| tasks.iter().find(|t| t.id.get().copied() == Some(tid)));
    // The submitter waits for the verdict now; their edit lock would
    // only stop the reviewer from editing.
    crate::lock::release(pool, id, actor.id)
        .await
        .log_warn("editor lock not released on submit");
    crate::page_log::record_or_warn(
        pool,
        id,
        crate::page_log::ACTION_WORKFLOW_SUBMIT,
        Some(actor.id),
        format!(
            "Submitted for review — workflow “{}”, first step “{}”.",
            workflow.name, first.name
        ),
        Some(serde_json::json!({
            "workflow_id": workflow.id.get().copied(),
            "workflow_name": workflow.name,
            "first_task": first.name,
        })),
    )
    .await;
    let Some(first) = waiting else {
        // Every step was automatic, so the review is over.
        let last = tasks.last().unwrap_or(first);
        // No reviewer agreed to it, so going live takes the publish right.
        let publish = super::route_perms::Requirement {
            codename: "cms_page.publish".to_owned(),
            page: Some((id, crate::permissions::Action::Publish)),
        };
        if page.status != crate::page::PageStatus::Published.as_str()
            && !super::route_perms::allows_id(pool, actor.id, actor.is_superuser, &publish).await
        {
            crate::page_log::record_or_warn(
                pool,
                id,
                crate::page_log::ACTION_WORKFLOW_APPROVE,
                Some(actor.id),
                "Every step passed, but the submitter can't publish; the page is not published.",
                Some(serde_json::json!({ "outcome": "publish_denied", "task_name": last.name })),
            )
            .await;
            return Ok(Ok(WorkflowDone::PublishDenied { task: last.name.clone() }));
        }
        return Ok(Ok(complete(env, actor, id, &last.name, "", &workflow.name, &page.title, actor.id).await?));
    };
    notify_workflow(
        env.mailer,
        env.mailer_from,
        pool,
        &env.tenant.slug,
        "submit",
        &workflow.name,
        &page.title,
        id,
        Some(&first.name),
        Some(actor.username),
        None,
        WorkflowRecipients::Role(first.role_id),
    )
    .await;
    Ok(Ok(WorkflowDone::Submitted { first_task: first.name.clone() }))
}

/// Approve the current step. `task_id`, when given, must still be the
/// current step. Approving the last step publishes the page, applying
/// any change held for this review first.
pub(crate) async fn approve(
    env: &WorkflowEnv<'_>,
    actor: &WorkflowActor<'_>,
    id: i64,
    comment: &str,
    task_id: Option<i64>,
) -> Outcome {
    let pool = env.pool;
    let Some(mut state) = crate::workflow::active_state_for_page(pool, id).await? else {
        return Ok(Err(WorkflowRefusal::NoActiveReview));
    };
    let tasks = crate::workflow::tasks_for(pool, state.workflow_id).await?;
    let Some(current_task) = state
        .current_task_id
        .and_then(|tid| tasks.iter().find(|t| t.id.get().copied() == Some(tid)))
    else {
        return Ok(Err(WorkflowRefusal::NoCurrentTask));
    };
    if !actor.is_superuser && !user_is_in_role(pool, actor.id, current_task.role_id).await? {
        return Ok(Err(WorkflowRefusal::NotInRole { task: current_task.name.clone(), approving: true }));
    }
    if task_id.is_some_and(|t| current_task.id.get().copied() != Some(t)) {
        return Ok(Err(WorkflowRefusal::AlreadyDecided));
    }
    let submitter_id = state.requested_by;
    let title = page_title(pool, id).await;
    let wf_name = workflow_name(pool, state.workflow_id).await;
    let outcome = crate::workflow::approve_current(pool, &mut state, &tasks, actor.id, comment).await?;
    match outcome {
        crate::workflow::ApproveOutcome::AlreadyDecided => Ok(Err(WorkflowRefusal::AlreadyDecided)),
        crate::workflow::ApproveOutcome::Advanced { next_task_id } => {
            let next = tasks.iter().find(|t| t.id.get().copied() == Some(next_task_id));
            let next_name = next.map_or("next step", |t| t.name.as_str()).to_owned();
            if let Some(nt) = next {
                notify_workflow(
                    env.mailer,
                    env.mailer_from,
                    pool,
                    &env.tenant.slug,
                    "approve_advance",
                    &wf_name,
                    &title,
                    id,
                    Some(&nt.name),
                    Some(actor.username),
                    Some(comment),
                    WorkflowRecipients::Role(nt.role_id),
                )
                .await;
            }
            crate::page_log::record_or_warn(
                pool,
                id,
                crate::page_log::ACTION_WORKFLOW_APPROVE,
                Some(actor.id),
                format!("Approved “{}” — advanced to “{next_name}”.", current_task.name),
                Some(serde_json::json!({
                    "outcome": "advanced",
                    "task_name": current_task.name,
                    "next_task_name": next_name,
                    "comment": comment,
                })),
            )
            .await;
            Ok(Ok(WorkflowDone::Advanced { task: current_task.name.clone(), next_task: next_name }))
        }
        crate::workflow::ApproveOutcome::Finished => {
            let done = complete(env, actor, id, &current_task.name, comment, &wf_name, &title, submitter_id).await?;
            Ok(Ok(done))
        }
    }
}

/// The review of page `id` ended approved at step `task`: apply the change
/// held for it, or publish the page.
#[allow(clippy::too_many_arguments)]
async fn complete(
    env: &WorkflowEnv<'_>,
    actor: &WorkflowActor<'_>,
    id: i64,
    task: &str,
    comment: &str,
    wf_name: &str,
    title: &str,
    submitter_id: i64,
) -> Result<WorkflowDone, AdminError> {
    let pool = env.pool;
    let published = crate::page::PageStatus::Published.as_str();
    let log_approval = |outcome: &'static str, message: String| {
        crate::page_log::record_or_warn(
            pool,
            id,
            crate::page_log::ACTION_WORKFLOW_APPROVE,
            Some(actor.id),
            message,
            Some(serde_json::json!({ "outcome": outcome, "task_name": task, "comment": comment })),
        )
    };
    let mut page = Page::objects().where_(Page::id.eq(id)).first(pool).await?.ok_or(AdminError::NotFound(id))?;
    // Changes to the live page held for this review go live now, through
    // the normal save path.
    if let Some(pending) = crate::pending_change::for_page(pool, id).await? {
        let applied = async {
            let saved = if pending.has_form() {
                let form = pending.form_map();
                let out = apply_page_edit(
                    pool,
                    env.tenant,
                    env.invalidator,
                    env.mailer,
                    env.mailer_from,
                    false,
                    id,
                    &form,
                    None,
                )
                .await?;
                match out {
                    Ok(out) => {
                        crate::pending_change::discard_form(pool, id).await?;
                        Some(out.page)
                    }
                    Err(_) => return Ok::<_, AdminError>(None),
                }
            } else {
                None
            };
            apply_held_translations(pool, id, pending.translations()).await?;
            Ok(Some(saved.unwrap_or_else(|| page.clone())))
        }
        .await;
        match applied {
            Ok(Some(saved)) => {
                crate::pending_change::discard(pool, id).await?;
                let was_published = page.status == published;
                page = saved;
                // The approved change itself takes the page down (or
                // archives or reschedules it): don't publish it again.
                if was_published && page.status != published {
                    log_approval("applied", format!("Approved “{task}” — workflow complete; change applied.")).await;
                    return Ok(WorkflowDone::Applied { task: task.to_owned(), status: page.status });
                }
            }
            // The change stays held, so the review can be submitted again.
            failed => {
                let reason = match failed {
                    Err(AdminError::Validation(msg)) => msg,
                    Err(e) => {
                        tracing::warn!(page_id = id, error = %e, "held change could not be applied on approval");
                        String::new()
                    }
                    Ok(_) => String::new(),
                };
                log_approval("not_applied", format!("Approved “{task}”, but the held change could not be applied."))
                    .await;
                return Ok(WorkflowDone::NotApplied { task: task.to_owned(), reason });
            }
        }
    }
    let now = chrono::Utc::now();
    let goes_live = page.status != published;
    if goes_live {
        page.status = published.to_owned();
        page.drop_contradicting_dates(now);
    }
    if page.published_at.is_none() {
        page.published_at = Some(now);
    }
    // #251 — workflow-finish publish bumps last-publish.
    page.last_published_at = Some(now);
    page.save(pool).await?;
    if goes_live {
        crate::revision::capture(pool, &page, Some(actor.id))
            .await
            .log_warn("revision not captured; the history has a gap");
    }
    // #692 — the same go-live effects as any other publish,
    // and the page's cached URL goes too.
    crate::page::went_live_effects(pool, &env.tenant.slug, &page, Some(actor.id)).await;
    crate::cache_invalidate::purge_everywhere(pool, env.invalidator.clone(), env.tenant.clone(), vec![page.url_path.clone()]).await;
    // #115 — notify-on-publish subscribers.
    crate::page_subscription::notify_publish(
        env.mailer,
        env.mailer_from,
        pool,
        &env.tenant.slug,
        id,
        &page.title,
        &page.url_path,
        Some(actor.username),
    )
    .await;
    notify_workflow(
        env.mailer,
        env.mailer_from,
        pool,
        &env.tenant.slug,
        "approve_finish",
        wf_name,
        title,
        id,
        Some(task),
        Some(actor.username),
        Some(comment),
        WorkflowRecipients::User(submitter_id),
    )
    .await;
    log_approval("finished", format!("Approved “{task}” — workflow complete; page auto-published.")).await;
    crate::page_log::record_or_warn(
        pool,
        id,
        crate::page_log::ACTION_PUBLISH,
        Some(actor.id),
        "Published via workflow approval.",
        Some(serde_json::json!({ "via": "workflow" })),
    )
    .await;
    Ok(WorkflowDone::Finished { task: task.to_owned() })
}

/// Reject the current step; the page goes back to its author. A comment
/// is required: the author sees it in the review history.
pub(crate) async fn reject(
    env: &WorkflowEnv<'_>,
    actor: &WorkflowActor<'_>,
    id: i64,
    comment: &str,
    task_id: Option<i64>,
) -> Outcome {
    let pool = env.pool;
    let Some(mut state) = crate::workflow::active_state_for_page(pool, id).await? else {
        return Ok(Err(WorkflowRefusal::NoActiveReview));
    };
    let tasks = crate::workflow::tasks_for(pool, state.workflow_id).await?;
    let Some(current_task) = state
        .current_task_id
        .and_then(|tid| tasks.iter().find(|t| t.id.get().copied() == Some(tid)))
    else {
        return Ok(Err(WorkflowRefusal::NoCurrentTask));
    };
    if !actor.is_superuser && !user_is_in_role(pool, actor.id, current_task.role_id).await? {
        return Ok(Err(WorkflowRefusal::NotInRole { task: current_task.name.clone(), approving: false }));
    }
    if task_id.is_some_and(|t| current_task.id.get().copied() != Some(t)) {
        return Ok(Err(WorkflowRefusal::AlreadyDecided));
    }
    if comment.trim().is_empty() {
        return Ok(Err(WorkflowRefusal::CommentRequired));
    }
    let submitter_id = state.requested_by;
    let workflow_id = state.workflow_id;
    if !crate::workflow::reject_current(pool, &mut state, actor.id, comment).await? {
        return Ok(Err(WorkflowRefusal::AlreadyDecided));
    }
    crate::page_log::record_or_warn(
        pool,
        id,
        crate::page_log::ACTION_WORKFLOW_REJECT,
        Some(actor.id),
        format!("Rejected “{}” — changes requested.", current_task.name),
        Some(serde_json::json!({ "task_name": current_task.name, "comment": comment })),
    )
    .await;
    notify_workflow(
        env.mailer,
        env.mailer_from,
        pool,
        &env.tenant.slug,
        "reject",
        &workflow_name(pool, workflow_id).await,
        &page_title(pool, id).await,
        id,
        Some(&current_task.name),
        Some(actor.username),
        Some(comment),
        WorkflowRecipients::User(submitter_id),
    )
    .await;
    Ok(Ok(WorkflowDone::Rejected { task: current_task.name.clone() }))
}

/// Cancel the page's active review.
pub(crate) async fn cancel(env: &WorkflowEnv<'_>, actor: &WorkflowActor<'_>, id: i64) -> Outcome {
    let pool = env.pool;
    let Some(mut state) = crate::workflow::active_state_for_page(pool, id).await? else {
        return Ok(Err(WorkflowRefusal::NoActiveReview));
    };
    let submitter_id = state.requested_by;
    let workflow_id = state.workflow_id;
    crate::workflow::cancel(pool, &mut state, actor.id).await?;
    crate::page_log::record_or_warn(
        pool,
        id,
        crate::page_log::ACTION_WORKFLOW_CANCEL,
        Some(actor.id),
        "Workflow cancelled.",
        Some(serde_json::json!({ "workflow_id": workflow_id })),
    )
    .await;
    notify_workflow(
        env.mailer,
        env.mailer_from,
        pool,
        &env.tenant.slug,
        "cancel",
        &workflow_name(pool, workflow_id).await,
        &page_title(pool, id).await,
        id,
        None,
        Some(actor.username),
        None,
        WorkflowRecipients::User(submitter_id),
    )
    .await;
    Ok(Ok(WorkflowDone::Cancelled))
}
