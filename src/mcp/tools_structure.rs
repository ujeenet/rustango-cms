//! MCP site-structure tools (#978): create and update admin-made page
//! types, move a page onto another type, delete a page. They run the
//! admin's own operations ([`crate::admin::page_ops`]) with the admin's
//! permission checks, acting as the key's user.

use rustango::core::Column as _;
use rustango::mcp::{McpContext, McpError};
use rustango::api::openapi::{OpenApiSchema, Schema};
use serde_json::{json, Value};

use crate::admin::page_ops::{self, DeleteRefusal, PageTypeInput};
use crate::page::{Page, PageStatus};
use crate::permissions::Action;

use super::{require_actor, require_codename, require_page_action};

/// The admin's page-type builder gate.
const BUILD: &str = "cms_page_type.build";

fn invalidator() -> std::sync::Arc<dyn crate::cache_invalidate::PageCacheInvalidator> {
    crate::task_queue::default_invalidator().unwrap_or_else(|| std::sync::Arc::new(crate::cache_invalidate::Noop))
}

fn type_json(pt: &crate::page_type_model::PageType) -> Value {
    json!({
        "id": pt.id.get().copied(),
        "type_name": pt.type_name,
        "verbose_name": pt.verbose_name,
        "view_mode": pt.view_mode,
        "workflow": pt.workflow,
        "allowed_parent_types": pt.allowed_parent_types,
        "allowed_child_types": pt.allowed_child_types,
    })
}

fn names(schema_desc: &str) -> Schema {
    Schema::array_of(Schema::string()).description(schema_desc)
}

// ------------------------------------------------------- create_page_type

#[derive(serde::Deserialize)]
struct CreatePageTypeInput {
    verbose_name: String,
    #[serde(default)]
    type_name: String,
    #[serde(default)]
    allowed_parents: Vec<String>,
    #[serde(default)]
    allowed_children: Vec<String>,
    #[serde(default)]
    view_mode: String,
    #[serde(default)]
    workflow: String,
    #[serde(default)]
    default_template: Option<String>,
}

impl OpenApiSchema for CreatePageTypeInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("verbose_name", Schema::string().description("the name editors see, e.g. \"Landing page\""))
            .property(
                "type_name",
                Schema::string().description("identifier; blank derives it from the name"),
            )
            .property("allowed_parents", names("type names this type may sit under; empty allows the top of the tree"))
            .property("allowed_children", names("type names allowed under it; empty allows any"))
            .property("view_mode", Schema::string().description("auto | html | api"))
            .property("workflow", Schema::string().description("review workflow name; empty publishes directly"))
            .property(
                "default_template",
                Schema::string().description("template pages of this type render with, checked like set_page_type_template"),
            )
            .required(["verbose_name"])
    }
}

rustango::register_mcp_tool!(
    "create_page_type",
    "Create a page type, as Page types → New does in the admin. Its body \
     fields are designed in the admin's field builder; until then pages of \
     the type hold the canonical fields (title, SEO) and the template. \
     Needs the page-type builder permission.",
    CreatePageTypeInput,
    |ctx: McpContext, input: CreatePageTypeInput| async move {
        let actor = require_actor(&ctx).await?;
        require_codename(&ctx.pool, &actor, BUILD).await?;
        let form = PageTypeInput {
            verbose_name: &input.verbose_name,
            type_name: &input.type_name,
            allowed_parents: input.allowed_parents.clone(),
            allowed_children: input.allowed_children.clone(),
            view_mode: &input.view_mode,
            workflow: &input.workflow,
        };
        let mut pt = page_ops::create_page_type(&ctx.pool, &form, Some(actor.id))
            .await
            .map_err(|e| McpError::internal(e.to_string()))?
            .map_err(McpError::invalid_params)?;
        if let Some(template) = input.default_template.filter(|t| !t.trim().is_empty()) {
            require_codename(&ctx.pool, &actor, crate::admin::TEMPLATE_EDIT_CODENAME).await?;
            super::tools_templates::check_page_template(&ctx, &template)?;
            pt.default_template = template;
            pt.save(&ctx.pool).await.map_err(McpError::from)?;
        }
        Ok::<_, McpError>(json!({ "ok": true, "action": "created", "page_type": type_json(&pt) }))
    },
);

// ------------------------------------------------------- update_page_type

#[derive(serde::Deserialize)]
struct UpdatePageTypeInput {
    type_name: String,
    #[serde(default)]
    verbose_name: Option<String>,
    #[serde(default)]
    allowed_parents: Option<Vec<String>>,
    #[serde(default)]
    allowed_children: Option<Vec<String>>,
    #[serde(default)]
    workflow: Option<String>,
}

impl OpenApiSchema for UpdatePageTypeInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("type_name", Schema::string().description("the admin-made type to change"))
            .property("verbose_name", Schema::string())
            .property("allowed_parents", names("replaces the list"))
            .property("allowed_children", names("replaces the list"))
            .property("workflow", Schema::string().description("empty publishes directly"))
            .required(["type_name"])
    }
}

rustango::register_mcp_tool!(
    "update_page_type",
    "Change an admin-made page type's name, placement rules or workflow. \
     Partial: unmentioned settings are kept. Code types (list_page_types \
     `editable: false`) are read-only. Needs the page-type builder permission.",
    UpdatePageTypeInput,
    |ctx: McpContext, input: UpdatePageTypeInput| async move {
        let actor = require_actor(&ctx).await?;
        require_codename(&ctx.pool, &actor, BUILD).await?;
        let current = crate::page_type_model::PageType::objects()
            .where_(crate::page_type_model::PageType::type_name.eq(input.type_name.clone()))
            .first(&ctx.pool)
            .await
            .map_err(McpError::from)?
            .ok_or_else(|| McpError::invalid_params(format!("no page type `{}`", input.type_name)))?;
        if crate::page_type::find_handler(&current.type_name).is_some() {
            return Err(McpError::invalid_params(format!(
                "`{}` is defined in code and can't be changed here",
                current.type_name
            )));
        }
        let verbose = input.verbose_name.unwrap_or_else(|| current.verbose_name.clone());
        let workflow = input.workflow.unwrap_or_else(|| current.workflow.clone());
        let form = PageTypeInput {
            verbose_name: &verbose,
            type_name: "",
            allowed_parents: input.allowed_parents.unwrap_or_else(|| current.allowed_parents()),
            allowed_children: input.allowed_children.unwrap_or_else(|| current.allowed_children()),
            view_mode: "",
            workflow: &workflow,
        };
        let pt = page_ops::update_page_type(&ctx.pool, current.id.get().copied().unwrap_or_default(), &form)
            .await
            .map_err(|e| McpError::internal(e.to_string()))?
            .map_err(McpError::invalid_params)?;
        Ok::<_, McpError>(json!({ "ok": true, "action": "updated", "page_type": type_json(&pt) }))
    },
);

// ------------------------------------------------------- change_page_type

#[derive(serde::Deserialize)]
struct ChangePageTypeInput {
    page_id: i64,
    page_type: String,
}

impl OpenApiSchema for ChangePageTypeInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("page_id", Schema::integer())
            .property("page_type", Schema::string().description("the new type's type_name"))
            .required(["page_id", "page_type"])
    }
}

rustango::register_mcp_tool!(
    "change_page_type",
    "Move a page onto another page type, keeping its id, URL, template \
     override, revisions and log. The new type must fit under the page's \
     parent and accept its children. Fields of the old type that the page \
     loses are listed in `dropped`. Needs the edit right on the page, and \
     the publish right when the page is live.",
    ChangePageTypeInput,
    |ctx: McpContext, input: ChangePageTypeInput| async move {
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::Edit).await?;
        let page = Page::objects()
            .where_(Page::id.eq(input.page_id))
            .first(&ctx.pool)
            .await
            .map_err(McpError::from)?
            .ok_or_else(|| McpError::invalid_params(format!("page {} not found", input.page_id)))?;
        if PageStatus::parse(&page.status).is_some_and(|s| s.is_public()) {
            require_page_action(&ctx.pool, &actor, input.page_id, Action::Publish).await?;
        }
        let tenant = ctx.agent.tenant_binding();
        let done = page_ops::change_page_type(
            &ctx.pool,
            &tenant,
            &invalidator(),
            input.page_id,
            &input.page_type,
            Some(actor.id),
        )
        .await
        .map_err(|e| McpError::internal(e.to_string()))?
        .map_err(McpError::invalid_params)?;
        Ok::<_, McpError>(json!({
            "ok": true,
            "action": "retyped",
            "page_id": input.page_id,
            "from": done.from,
            "to": done.to,
            "dropped": done.dropped,
        }))
    },
);

// ------------------------------------------------------------ delete_page

#[derive(serde::Deserialize)]
struct DeletePageInput {
    page_id: i64,
}

impl OpenApiSchema for DeletePageInput {
    fn openapi_schema() -> Schema {
        Schema::object().property("page_id", Schema::integer()).required(["page_id"])
    }
}

rustango::register_mcp_tool!(
    "delete_page",
    "Delete a page for good. Refused while it is archived, has child pages, \
     or is the root a hostname serves. Aliases of it become standalone \
     pages; redirects linked to it are disabled. To take a page off the \
     site but keep it, use update_page with status `draft` or `archived`. \
     Needs the delete right on the page.",
    DeletePageInput,
    |ctx: McpContext, input: DeletePageInput| async move {
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::Delete).await?;
        let tenant = ctx.agent.tenant_binding();
        let done = page_ops::delete_page(&ctx.pool, &tenant, &invalidator(), input.page_id)
            .await
            .map_err(|e| McpError::internal(e.to_string()))?
            .map_err(|r| {
                McpError::invalid_params(match r {
                    DeleteRefusal::Archived { title } => {
                        format!("“{title}” is archived — set it back to draft before deleting it")
                    }
                    DeleteRefusal::HasChildren { title, count } => {
                        format!("“{title}” has {count} child page(s) — delete or move them first")
                    }
                    DeleteRefusal::ServesHosts { title, hosts } => {
                        format!("“{title}” is the root served by {hosts} — a person must change that on the Sites screen")
                    }
                })
            })?;
        Ok::<_, McpError>(json!({
            "ok": true,
            "action": "deleted",
            "page_id": input.page_id,
            "title": done.title,
            "promoted_aliases": done.promoted_aliases,
        }))
    },
);
