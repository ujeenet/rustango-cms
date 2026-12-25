//! MCP media-library management (#983): edit an item's details, replace
//! its file in place, delete it, find unused items, create and change
//! collections. They run the admin's own operations
//! ([`crate::admin::media_ops`]) acting as the key's user.
//!
//! Rights: the codename the admin's media screens need
//! (`cms_media.edit`, `cms_media.delete`, `cms_media_collection.add` /
//! `.edit`), or — for an item in a collection — that collection's own
//! grant (Media → Collections → Permissions), as a page-level grant
//! stands in for `cms_page.*` in the admin.

use rustango::core::Column as _;
use rustango::mcp::{McpContext, McpError};
use rustango::api::openapi::{OpenApiSchema, Schema};
use serde_json::{json, Value};

use crate::admin::media_ops::{self, CollectionInput, MediaEdit};
use crate::admin::AdminError;
use crate::media::{Media, MediaCollection};
use crate::permissions::Action;

use super::{require_actor, require_codename, ToolActor, FORBIDDEN};

fn internal(e: impl std::fmt::Display) -> McpError {
    McpError::internal(e.to_string())
}

/// Does `actor` hold `<prefix>.<action>`, or `action` on `collection`
/// through its per-collection grants?
async fn has_right(
    pool: &rustango::sql::Pool,
    actor: &ToolActor,
    prefix: &str,
    collection: Option<i64>,
    action: Action,
) -> Result<bool, McpError> {
    if actor.is_superuser {
        return Ok(true);
    }
    let codes = crate::permissions::user_codenames(pool, actor.id).await.map_err(internal)?;
    if codes.contains(&format!("{prefix}.{}", action.as_str())) {
        return Ok(true);
    }
    match collection {
        Some(cid) => crate::permissions::user_can_in_collection(pool, actor.id, cid, action)
            .await
            .map_err(internal),
        None => Ok(false),
    }
}

/// [`has_right`] or a refusal naming what is missing.
async fn require_right(
    pool: &rustango::sql::Pool,
    actor: &ToolActor,
    prefix: &str,
    collection: Option<i64>,
    action: Action,
) -> Result<(), McpError> {
    if has_right(pool, actor, prefix, collection, action).await? {
        return Ok(());
    }
    let codename = format!("{prefix}.{}", action.as_str());
    Err(McpError::new(
        FORBIDDEN,
        match collection {
            Some(cid) => format!(
                "permission `{codename}`, or `{}` on collection {cid}, required",
                action.as_str()
            ),
            None => format!("permission `{codename}` required"),
        },
    ))
}

async fn media_by_id(pool: &rustango::sql::Pool, id: i64) -> Result<Media, McpError> {
    Media::objects()
        .where_(Media::id.eq(id))
        .first(pool)
        .await
        .map_err(McpError::from)?
        .ok_or_else(|| McpError::invalid_params(format!("media {id} not found — see list_media")))
}

async fn collection_by_id(pool: &rustango::sql::Pool, id: i64) -> Result<MediaCollection, McpError> {
    MediaCollection::objects()
        .where_(MediaCollection::id.eq(id))
        .first(pool)
        .await
        .map_err(McpError::from)?
        .ok_or_else(|| McpError::invalid_params(format!("collection {id} not found — see list_collections")))
}

fn media_json(m: &Media) -> Value {
    let id = m.id.get().copied().unwrap_or_default();
    json!({
        "id": id,
        "title": m.title,
        "alt_text": m.alt_text,
        "description": m.description,
        "filename": m.filename,
        "kind": m.kind,
        "mime": m.mime,
        "size": m.size,
        "width": m.width,
        "height": m.height,
        "collection_id": m.collection_id,
        "focal_point": m.focal_point_x.zip(m.focal_point_y).map(|(x, y)| json!({ "x": x, "y": y })),
        "url": m.public_url(),
        "thumb_url": crate::rendition::rendition_url_for(id, "max-640x480", Some(&m.content_hash)),
    })
}

/// `0` is the agent's way to say "no collection".
fn collection_arg(raw: i64) -> Option<i64> {
    (raw > 0).then_some(raw)
}

// ----------------------------------------------------------- update_media

#[derive(serde::Deserialize)]
struct UpdateMediaInput {
    media_id: i64,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    alt_text: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    collection_id: Option<i64>,
    #[serde(default)]
    focal_point_x: Option<f32>,
    #[serde(default)]
    focal_point_y: Option<f32>,
}

impl OpenApiSchema for UpdateMediaInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("media_id", Schema::integer())
            .property("title", Schema::string())
            .property(
                "alt_text",
                Schema::string().description("shared by every page that shows the item without its own alt text"),
            )
            .property("description", Schema::string())
            .property("collection_id", Schema::integer().description("move into this collection; 0 for none"))
            .property(
                "focal_point_x",
                Schema::number().description("images only: 0..1 from the left; give with focal_point_y"),
            )
            .property("focal_point_y", Schema::number().description("images only: 0..1 from the top"))
            .required(["media_id"])
    }
}

rustango::register_mcp_tool!(
    "update_media",
    "Change a library item's title, alt text, description, collection or \
     (images) focal point, as the admin's image editor does. Partial: \
     unmentioned details are kept. A new focal point regenerates the \
     item's crops. Needs the media change permission, or the change right \
     on the item's collection; moving it needs the add right on the target \
     collection too.",
    UpdateMediaInput,
    |ctx: McpContext, input: UpdateMediaInput| async move {
        let actor = require_actor(&ctx).await?;
        let mut media = media_by_id(&ctx.pool, input.media_id).await?;
        require_right(&ctx.pool, &actor, "cms_media", media.collection_id, Action::Edit).await?;
        let collection_id = match input.collection_id.map(collection_arg) {
            Some(target) if target != media.collection_id => {
                if let Some(cid) = target {
                    collection_by_id(&ctx.pool, cid).await?;
                }
                require_right(&ctx.pool, &actor, "cms_media", target, Action::Add).await?;
                target
            }
            _ => media.collection_id,
        };
        let (focal_point_x, focal_point_y) = match (input.focal_point_x, input.focal_point_y) {
            (None, None) => (media.focal_point_x, media.focal_point_y),
            (Some(x), Some(y)) if media.kind == "image" => (Some(x), Some(y)),
            (Some(_), Some(_)) => {
                return Err(McpError::invalid_params(format!(
                    "media {} is a {} — only images have a focal point",
                    input.media_id, media.kind
                )))
            }
            _ => {
                return Err(McpError::invalid_params(
                    "give focal_point_x and focal_point_y together",
                ))
            }
        };
        let edit = MediaEdit {
            title: input.title.unwrap_or_else(|| media.title.clone()),
            alt_text: input.alt_text.unwrap_or_else(|| media.alt_text.clone()),
            description: input.description.unwrap_or_else(|| media.description.clone()),
            focal_point_x,
            focal_point_y,
            collection_id,
        };
        let crops_regenerated = media_ops::update_media(&ctx.pool, &ctx.agent.tenant, &mut media, edit)
            .await
            .map_err(internal)?;
        Ok::<_, McpError>(json!({
            "ok": true,
            "action": "updated",
            "media": media_json(&media),
            "crops_regenerated": crops_regenerated,
        }))
    },
);

// ---------------------------------------------------------- replace_media

#[derive(serde::Deserialize)]
struct ReplaceMediaInput {
    media_id: i64,
    filename: String,
    content_base64: String,
}

impl OpenApiSchema for ReplaceMediaInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("media_id", Schema::integer())
            .property("filename", Schema::string())
            .property(
                "content_base64",
                Schema::string().description("base64-encoded file bytes (standard alphabet)"),
            )
            .required(["media_id", "filename", "content_base64"])
    }
}

rustango::register_mcp_tool!(
    "replace_media",
    "Replace a library item's file, keeping its id, title, alt text and \
     focal point, so every page using it shows the new file. The new file \
     must be the same kind (an image for an image). Old crops are purged. \
     Needs the media change permission, or the change right on the item's \
     collection.",
    ReplaceMediaInput,
    |ctx: McpContext, input: ReplaceMediaInput| async move {
        let actor = require_actor(&ctx).await?;
        let media = media_by_id(&ctx.pool, input.media_id).await?;
        require_right(&ctx.pool, &actor, "cms_media", media.collection_id, Action::Edit).await?;
        let bytes = super::tools_write::base64_decode(&input.content_base64).ok_or_else(|| {
            McpError::invalid_params("content_base64 is not valid standard base64")
        })?;
        let media = media_ops::replace_media(&ctx.pool, &ctx.agent.tenant, media, &input.filename, bytes)
            .await
            .map_err(internal)?
            .map_err(|r| McpError::invalid_params(r.0.to_string()))?;
        Ok::<_, McpError>(json!({ "ok": true, "action": "replaced", "media": media_json(&media) }))
    },
);

// ----------------------------------------------------------- delete_media

#[derive(serde::Deserialize)]
struct DeleteMediaInput {
    media_id: i64,
    #[serde(default)]
    force: bool,
}

impl OpenApiSchema for DeleteMediaInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("media_id", Schema::integer())
            .property(
                "force",
                Schema::boolean().description(
                    "delete even though pages, library elements or settings use it; they lose the item",
                ),
            )
            .required(["media_id"])
    }
}

fn use_json(u: &crate::media_usage::Use) -> Value {
    use crate::media_usage::Use;
    match u {
        Use::Page { id, title, url_path, status } => {
            json!({ "kind": "page", "id": id, "title": title, "url_path": url_path, "status": status })
        }
        Use::Library { id, title } => json!({ "kind": "library", "id": id, "title": title }),
        Use::Category { id, title, taxonomy } => {
            json!({ "kind": "category", "id": id, "title": title, "taxonomy": taxonomy })
        }
        Use::Setting { scope } => json!({ "kind": "setting", "scope": scope }),
    }
}

rustango::register_mcp_tool!(
    "delete_media",
    "Delete a library item, its file and its crops, for good. Refused while \
     a page, library element, category or setting uses it — the refusal lists where; \
     take it off those first, or pass `force: true`, which needs the media \
     delete permission itself (a collection's delete right only removes \
     unused items). Needs the media delete permission, or the delete right \
     on the item's collection.",
    DeleteMediaInput,
    |ctx: McpContext, input: DeleteMediaInput| async move {
        let actor = require_actor(&ctx).await?;
        let media = media_by_id(&ctx.pool, input.media_id).await?;
        require_right(&ctx.pool, &actor, "cms_media", media.collection_id, Action::Delete).await?;
        let uses = crate::media_usage::uses_of(&ctx.pool, input.media_id).await.map_err(internal)?;
        if !uses.is_empty() {
            if !input.force {
                let listed: Vec<Value> = uses.iter().take(10).map(use_json).collect();
                return Err(McpError::invalid_params(format!(
                    "media {} is in use in {} place(s): {} — take it off those first, or pass \
                     `force: true` if they should lose it",
                    input.media_id,
                    uses.len(),
                    Value::Array(listed)
                )));
            }
            require_codename(&ctx.pool, &actor, "cms_media.delete").await?;
        }
        let summary = media_json(&media);
        media_ops::delete_media(&ctx.pool, &ctx.agent.tenant, media).await.map_err(internal)?;
        Ok::<_, McpError>(json!({
            "ok": true,
            "action": "deleted",
            "media": summary,
            "was_used_in": uses.iter().map(use_json).collect::<Vec<_>>(),
        }))
    },
);

// ------------------------------------------------------ list_unused_media

#[derive(serde::Deserialize)]
struct ListUnusedMediaInput {
    #[serde(default)]
    limit: Option<usize>,
}

impl OpenApiSchema for ListUnusedMediaInput {
    fn openapi_schema() -> Schema {
        Schema::object().property("limit", Schema::integer().description("default 100, at most 500"))
    }
}

rustango::register_mcp_tool!(
    "list_unused_media",
    "List library items no page, library element or setting uses, newest \
     first — the admin's Unused media report. Needs the media view \
     permission.",
    ListUnusedMediaInput,
    |ctx: McpContext, input: ListUnusedMediaInput| async move {
        let actor = require_actor(&ctx).await?;
        require_codename(&ctx.pool, &actor, "cms_media.view").await?;
        let report = media_ops::unused_media(&ctx.pool).await.map_err(internal)?;
        let limit = input.limit.unwrap_or(100).clamp(1, 500);
        let items: Vec<Value> = report.unused.iter().take(limit).map(media_json).collect();
        Ok::<_, McpError>(json!({
            "total_media": report.total,
            "used": report.used,
            "unused_count": report.unused.len(),
            "unused": items,
        }))
    },
);

// ------------------------------------------------------ upsert_collection

#[derive(serde::Deserialize)]
struct UpsertCollectionInput {
    #[serde(default)]
    id: Option<i64>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    parent_id: Option<i64>,
    #[serde(default)]
    sort_order: Option<i32>,
}

impl OpenApiSchema for UpsertCollectionInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("id", Schema::integer().description("the collection to change; omitted creates one"))
            .property("name", Schema::string().description("required when creating"))
            .property("parent_id", Schema::integer().description("the collection it sits in; 0 for the top"))
            .property("sort_order", Schema::integer())
    }
}

rustango::register_mcp_tool!(
    "upsert_collection",
    "Create a media collection, or rename, move or reorder one (`id`). \
     Partial on change. Creating needs the collection add permission or \
     the add right on the parent; changing needs the collection change \
     permission or the change right on that collection, and moving it \
     under another parent the add right there.",
    UpsertCollectionInput,
    |ctx: McpContext, input: UpsertCollectionInput| async move {
        let actor = require_actor(&ctx).await?;
        let prefix = "cms_media_collection";
        let existing = match input.id {
            Some(id) => Some(collection_by_id(&ctx.pool, id).await?),
            None => None,
        };
        let parent_id = match input.parent_id {
            Some(raw) => collection_arg(raw),
            None => existing.as_ref().and_then(|c| c.parent_id),
        };
        if let Some(pid) = parent_id {
            collection_by_id(&ctx.pool, pid).await?;
        }
        match &existing {
            None => require_right(&ctx.pool, &actor, prefix, parent_id, Action::Add).await?,
            Some(c) => {
                let id = c.id.get().copied().unwrap_or_default();
                require_right(&ctx.pool, &actor, prefix, Some(id), Action::Edit).await?;
                if parent_id != c.parent_id {
                    require_right(&ctx.pool, &actor, prefix, parent_id, Action::Add).await?;
                    if let Some(pid) = parent_id.filter(|pid| *pid != id) {
                        if media_ops::is_within(&ctx.pool, id, pid).await.map_err(internal)? {
                            return Err(McpError::invalid_params(format!(
                                "collection {pid} is inside collection {id} — a collection can't \
                                 move under its own subtree"
                            )));
                        }
                    }
                }
            }
        }
        let name = input
            .name
            .or_else(|| existing.as_ref().map(|c| c.name.clone()))
            .unwrap_or_default();
        let form = CollectionInput { name: &name, parent_id, sort_order: input.sort_order };
        let row = media_ops::save_collection(&ctx.pool, input.id, &form)
            .await
            .map_err(|e| match e {
                AdminError::NotFound(id) => McpError::invalid_params(format!("collection {id} not found")),
                e => internal(e),
            })?
            .map_err(McpError::invalid_params)?;
        Ok::<_, McpError>(json!({
            "ok": true,
            "action": if existing.is_some() { "updated" } else { "created" },
            "collection": {
                "id": row.id.get().copied(),
                "name": row.name,
                "parent_id": row.parent_id,
                "sort_order": row.sort_order,
            },
        }))
    },
);
