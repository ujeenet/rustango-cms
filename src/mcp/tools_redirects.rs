//! MCP redirect tools (#982): list, create or change, and delete the
//! site's redirects. They run the admin's own operations
//! ([`crate::admin::redirect_ops`]) with the codenames the Redirects
//! screen needs, acting as the key's user.

use rustango::core::Column as _;
use rustango::mcp::{McpContext, McpError};
use rustango::api::openapi::{OpenApiSchema, Schema};
use rustango::sql::FetcherPool as _;
use serde_json::{json, Value};

use crate::admin::redirect_ops::{self, RedirectInput, RedirectRefusal, Shadow};
use crate::admin::AdminError;
use crate::page::Page;
use crate::redirect::Redirect;

use super::{require_actor, require_any_codename, require_codename};

fn admin_err(e: AdminError) -> McpError {
    match e {
        AdminError::NotFound(id) => {
            McpError::invalid_params(format!("redirect {id} not found — see list_redirects"))
        }
        e => McpError::internal(e.to_string()),
    }
}

fn redirect_json(r: &Redirect) -> Value {
    json!({
        "id": r.id.get().copied(),
        "from_path": r.from_path,
        "to_path": r.to_path,
        "to_page_id": r.to_page_id,
        "from_page_id": r.from_page_id,
        "status": if r.is_permanent { 301 } else { 302 },
        "enabled": r.is_active,
        "disabled_reason": r.disabled_reason,
        "overrides_live": r.overrides_live,
        "note": r.note,
        "hit_count": r.hit_count,
        "last_hit_at": r.last_hit_at,
    })
}

// --------------------------------------------------------- list_redirects

#[derive(serde::Deserialize)]
struct ListRedirectsInput {
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    enabled: Option<bool>,
    #[serde(default)]
    limit: Option<usize>,
}

impl OpenApiSchema for ListRedirectsInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property(
                "path",
                Schema::string().description("only rules whose from-path, destination or note contains this"),
            )
            .property("enabled", Schema::boolean().description("only enabled (true) or disabled (false) rules"))
            .property("limit", Schema::integer().description("default 100, at most 500"))
    }
}

rustango::register_mcp_tool!(
    "list_redirects",
    "List the site's redirects (from-path → destination, 301/302, enabled, \
     hit count), sorted by from-path, optionally filtered by a path \
     fragment. Needs the redirect view permission.",
    ListRedirectsInput,
    |ctx: McpContext, input: ListRedirectsInput| async move {
        let actor = require_actor(&ctx).await?;
        require_codename(&ctx.pool, &actor, "cms_redirect.view").await?;
        let mut rows: Vec<Redirect> = Redirect::objects()
            .order_by(&[("from_path", false)])
            .fetch(&ctx.pool)
            .await
            .map_err(McpError::from)?;
        let needle = input.path.as_deref().unwrap_or("").trim().to_lowercase();
        rows.retain(|r| {
            (needle.is_empty() || redirect_ops::search_matches(r, &needle))
                && input.enabled.is_none_or(|on| r.is_active == on)
        });
        let total = rows.len();
        let limit = input.limit.unwrap_or(100).clamp(1, 500);
        let redirects: Vec<Value> = rows.iter().take(limit).map(redirect_json).collect();
        Ok::<_, McpError>(json!({ "total": total, "redirects": redirects }))
    },
);

// -------------------------------------------------------- upsert_redirect

#[derive(serde::Deserialize)]
struct UpsertRedirectInput {
    #[serde(default)]
    id: Option<i64>,
    from_path: String,
    #[serde(default)]
    to_page_id: Option<i64>,
    #[serde(default)]
    to_url: Option<String>,
    #[serde(default)]
    status: Option<u16>,
    #[serde(default)]
    enabled: Option<bool>,
    #[serde(default)]
    overrides_live: Option<bool>,
    #[serde(default)]
    note: Option<String>,
}

impl OpenApiSchema for UpsertRedirectInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property(
                "id",
                Schema::integer().description("the rule to change; omitted, the rule with this from_path is changed, or a new one created"),
            )
            .property(
                "from_path",
                Schema::string().description("the old address, e.g. /old-page; one `*` matches a subtree (/old/*)"),
            )
            .property(
                "to_page_id",
                Schema::integer().description("destination page; the rule follows the page when it moves"),
            )
            .property(
                "to_url",
                Schema::string().description("destination path or absolute URL, when not a page"),
            )
            .property("status", Schema::integer().description("301 (permanent, default) or 302 (temporary)"))
            .property("enabled", Schema::boolean().description("turn the rule on or off; new rules start on"))
            .property(
                "overrides_live",
                Schema::boolean().description("serve even when a published page exists at from_path"),
            )
            .property("note", Schema::string())
            .required(["from_path"])
    }
}

rustango::register_mcp_tool!(
    "upsert_redirect",
    "Create a redirect, or change one (by `id`, else the rule already on \
     `from_path`). The destination is a page (`to_page_id`) or a path/URL \
     (`to_url`). Refused when it would loop back to its own from-path, or \
     when a published page lives at from_path (the page wins, so the rule \
     would never serve) unless `overrides_live` is set. Partial on change: \
     unmentioned settings are kept. Needs the redirect add permission to \
     create and the change permission to edit.",
    UpsertRedirectInput,
    |ctx: McpContext, input: UpsertRedirectInput| async move {
        let actor = require_actor(&ctx).await?;
        require_any_codename(&ctx.pool, &actor, &["cms_redirect.add", "cms_redirect.edit"]).await?;
        let from = input.from_path.trim().to_owned();
        let existing = match input.id {
            Some(id) => Some(redirect_ops::find(&ctx.pool, id).await.map_err(admin_err)?),
            None => Redirect::objects()
                .where_(Redirect::from_path.eq(from.clone()))
                .first(&ctx.pool)
                .await
                .map_err(McpError::from)?,
        };
        let codename = if existing.is_some() { "cms_redirect.edit" } else { "cms_redirect.add" };
        require_codename(&ctx.pool, &actor, codename).await?;
        if let Some(id) = input.id {
            let taken = Redirect::objects()
                .where_(Redirect::from_path.eq(from.clone()))
                .first(&ctx.pool)
                .await
                .map_err(McpError::from)?
                .and_then(|r| r.id.get().copied())
                .filter(|other| *other != id);
            if let Some(other) = taken {
                return Err(McpError::invalid_params(format!(
                    "redirect {other} already starts at {from} — change or delete that one instead"
                )));
            }
        }

        let is_permanent = match input.status {
            None => existing.as_ref().is_none_or(|r| r.is_permanent),
            Some(301) => true,
            Some(302) => false,
            Some(other) => {
                return Err(McpError::invalid_params(format!(
                    "status {other} is not a redirect status — use 301 (permanent) or 302 (temporary)"
                )))
            }
        };
        let (to_path, to_page_id) = match (input.to_page_id, input.to_url.as_deref().map(str::trim)) {
            (Some(_), Some(url)) if !url.is_empty() => {
                return Err(McpError::invalid_params(
                    "give either `to_page_id` or `to_url`, not both",
                ))
            }
            (Some(pid), _) => {
                let page = Page::objects()
                    .where_(Page::id.eq(pid))
                    .first(&ctx.pool)
                    .await
                    .map_err(McpError::from)?
                    .ok_or_else(|| {
                        McpError::invalid_params(format!("page {pid} not found — see search_pages"))
                    })?;
                (page.url_path, Some(pid))
            }
            (None, Some(url)) if !url.is_empty() => (url.to_owned(), None),
            (None, _) => match &existing {
                Some(r) => (r.to_path.clone(), r.to_page_id),
                None => {
                    return Err(McpError::invalid_params(
                        "give the destination: `to_page_id` (a page) or `to_url` (a path or URL)",
                    ))
                }
            },
        };
        // A rule picked from a page re-reads that page's address, so keep
        // the page only while the from-path is unchanged.
        let from_page_id = existing
            .as_ref()
            .filter(|r| r.from_path == from)
            .and_then(|r| r.from_page_id);
        let form = RedirectInput {
            from_path: from,
            to_path,
            from_page_id,
            to_page_id,
            is_permanent,
            overrides_live: input
                .overrides_live
                .unwrap_or_else(|| existing.as_ref().is_some_and(|r| r.overrides_live)),
            note: input
                .note
                .unwrap_or_else(|| existing.as_ref().map(|r| r.note.clone()).unwrap_or_default()),
        };
        let id = existing.as_ref().and_then(|r| r.id.get().copied());
        // A rule already hidden by a page (saved in the admin, with its
        // warning) can still be changed or disabled; only a new from-path
        // is refused.
        let refuse_shadowed = existing.as_ref().is_none_or(|r| r.from_path != form.from_path);
        let saved = redirect_ops::save_redirect(&ctx.pool, id, form, refuse_shadowed)
            .await
            .map_err(admin_err)?
            .map_err(|r| {
                McpError::invalid_params(match r {
                    RedirectRefusal::ShadowedByLivePage => {
                        "a published page lives at that from-path and wins over the redirect, \
                         so it would never serve — unpublish or move the page first, or set \
                         `overrides_live: true` to send its visitors away"
                            .to_owned()
                    }
                    other => other.message().unwrap_or_default().to_owned(),
                })
            })?;
        let mut row = saved.row;
        if let Some(enabled) = input.enabled.filter(|on| *on != row.is_active) {
            let reason = format!("Disabled by {}", actor.username);
            row = redirect_ops::set_enabled(&ctx.pool, row.id.get().copied().unwrap_or_default(), enabled, &reason)
                .await
                .map_err(admin_err)?;
        }
        let mut out = json!({
            "ok": true,
            "action": if id.is_some() { "updated" } else { "created" },
            "redirect": redirect_json(&row),
        });
        if saved.shadow == Shadow::WildcardOverride {
            out["warning"] = json!(
                "a wildcard that overrides live pages sends every page under this pattern away; \
                 check the pattern"
            );
        }
        Ok::<_, McpError>(out)
    },
);

// -------------------------------------------------------- delete_redirect

#[derive(serde::Deserialize)]
struct DeleteRedirectInput {
    id: i64,
}

impl OpenApiSchema for DeleteRedirectInput {
    fn openapi_schema() -> Schema {
        Schema::object().property("id", Schema::integer()).required(["id"])
    }
}

rustango::register_mcp_tool!(
    "delete_redirect",
    "Delete a redirect for good; visitors to its old address then get the \
     page there, or a 404. To keep it but stop it serving, use \
     upsert_redirect with `enabled: false`. Needs the redirect delete \
     permission.",
    DeleteRedirectInput,
    |ctx: McpContext, input: DeleteRedirectInput| async move {
        let actor = require_actor(&ctx).await?;
        require_codename(&ctx.pool, &actor, "cms_redirect.delete").await?;
        let label = redirect_ops::delete_redirect(&ctx.pool, input.id).await.map_err(admin_err)?;
        Ok::<_, McpError>(json!({ "ok": true, "action": "deleted", "id": input.id, "redirect": label }))
    },
);
