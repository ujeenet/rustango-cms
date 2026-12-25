//! MCP library, form and category tools (#984): read a library item with
//! its revisions and translations and revert it, list and publish forms,
//! read a form's submissions, list vocabularies, save categories and file
//! a page under them. They run the admin's own operations
//! ([`crate::admin::content_ops`]) with the admin's permission checks,
//! acting as the key's user. Creating and editing items, forms included,
//! is `upsert_snippet`.

use std::collections::BTreeMap;

use rustango::core::Column as _;
use rustango::mcp::{McpContext, McpError};
use rustango::api::openapi::{OpenApiSchema, Schema};
use rustango::sql::{CounterPool as _, FetcherPool as _};
use serde::Deserialize as _;
use serde_json::{json, Value};

use crate::admin::content_ops::{self, CategoryRefusal};
use crate::category::model::{Category, NewCategory};
use crate::permissions::Action;
use crate::snippet::Snippet;

use super::{require_actor, require_any_codename, require_codename, require_page_action, FORBIDDEN};

const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 200;

/// The admin's gate for the Forms screen and a form's submissions.
const LIBRARY_VIEW: &str = "cms_library.view";
/// The admin's gate for the taxonomies screens.
const CATEGORY_VIEW: &str = "cms_page.view";

fn window(limit: Option<usize>, offset: Option<usize>) -> (usize, usize) {
    (crate::api::query::clamp_page_size(limit, DEFAULT_LIMIT, MAX_LIMIT), offset.unwrap_or(0))
}

fn internal(e: impl std::fmt::Display) -> McpError {
    McpError::internal(e.to_string())
}

/// A missing form is the agent's to fix; anything else is ours.
fn form_lookup_error(e: crate::admin::AdminError, form_id: i64) -> McpError {
    match e {
        crate::admin::AdminError::NotFound(_) => {
            McpError::invalid_params(format!("form {form_id} not found — list_forms lists them"))
        }
        other => internal(other),
    }
}

fn paging(schema: Schema) -> Schema {
    schema
        .property("limit", Schema::integer().description("default 50, max 200"))
        .property("offset", Schema::integer().description("rows to skip, for the next page"))
}

/// Library item `id`, once the actor holds the `action` right on its
/// type. A missing id answers "not found" only to a holder of the
/// library-wide right, so ids can't be probed without it.
async fn library_item(
    ctx: &McpContext,
    actor: &super::ToolActor,
    id: i64,
    action: &str,
) -> Result<Snippet, McpError> {
    let found = Snippet::objects().where_(Snippet::id.eq(id)).first(&ctx.pool).await.map_err(McpError::from)?;
    let Some(s) = found else {
        require_codename(&ctx.pool, actor, &format!("cms_library.{action}")).await?;
        return Err(McpError::invalid_params(format!(
            "library item {id} not found — list_snippets lists them"
        )));
    };
    require_library(ctx, actor, &s.type_name, action).await?;
    type_allows(&s, action == "edit")?;
    Ok(s)
}

/// The library-wide grant or the per-type one for `action`, as
/// `upsert_snippet` checks it.
async fn require_library(
    ctx: &McpContext,
    actor: &super::ToolActor,
    type_name: &str,
    action: &str,
) -> Result<(), McpError> {
    require_any_codename(
        &ctx.pool,
        actor,
        &[&format!("cms_library.{action}"), &format!("cms_library_item__{type_name}.{action}")],
    )
    .await
}

/// The type's own row filter (#759): `false` hides the item.
fn type_allows(s: &Snippet, edit: bool) -> Result<(), McpError> {
    let Some(h) = crate::library::find_handler(&s.type_name) else {
        return Ok(());
    };
    let allowed = if edit { h.can_edit(s) } else { h.can_view(s) };
    if allowed {
        Ok(())
    } else {
        Err(McpError::new(
            FORBIDDEN,
            format!(
                "library type `{}` refuses {} item {}",
                s.type_name,
                if edit { "edits to" } else { "access to" },
                s.id.get().copied().unwrap_or_default()
            ),
        ))
    }
}

#[derive(serde::Deserialize)]
struct IdInput {
    id: i64,
}

impl OpenApiSchema for IdInput {
    fn openapi_schema() -> Schema {
        Schema::object().property("id", Schema::integer()).required(["id"])
    }
}

// ------------------------------------------------------- get_library_item

rustango::register_mcp_tool!(
    "get_library_item",
    "Read one library item (see list_snippets) with its revisions (newest \
     first, up to 50) and its translations by locale. For a form, \
     `unpublished_changes` says whether its draft differs from the live \
     form. Needs library view rights.",
    IdInput,
    |ctx: McpContext, input: IdInput| async move {
        let actor = require_actor(&ctx).await?;
        let s = library_item(&ctx, &actor, input.id, "view").await?;
        let revisions: Vec<Value> = crate::snippet::revisions_for(&ctx.pool, input.id)
            .await
            .map_err(McpError::from)?
            .iter()
            .take(50)
            .map(|r| {
                json!({
                    "sequence": r.sequence,
                    "captured_at": r.captured_at.get().map(|t| t.to_rfc3339()),
                    "captured_by": r.captured_by,
                })
            })
            .collect();
        let rows: Vec<crate::snippet_translation::SnippetTranslation> =
            crate::snippet_translation::SnippetTranslation::objects()
                .where_(crate::snippet_translation::SnippetTranslation::snippet_id.eq(input.id))
                .fetch(&ctx.pool)
                .await
                .map_err(McpError::from)?;
        let locales: BTreeMap<i64, String> = crate::locale::Locale::objects()
            .fetch(&ctx.pool)
            .await
            .map_err(McpError::from)?
            .into_iter()
            .filter_map(|l| l.id.get().copied().map(|id| (id, l.code)))
            .collect();
        let mut translations: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        for t in rows.into_iter().filter(|t| !t.value.is_empty()) {
            if let Some(code) = locales.get(&t.locale_id) {
                translations.entry(code.clone()).or_default().insert(t.field_path, t.value);
            }
        }
        let mut item = json!({
            "id": s.id.get().copied(),
            "type_name": s.type_name,
            "slug": s.slug,
            "folder_path": s.folder_path,
            "title": s.title,
            "body_markdown": s.body_markdown,
            "data": s.data,
            "updated_at": s.updated_at.get().map(|t| t.to_rfc3339()),
            "revisions": revisions,
            "translations": translations,
        });
        if s.type_name == "form" {
            item["unpublished_changes"] = json!(crate::forms::schema::has_unpublished_changes(&s.data));
        }
        Ok::<_, McpError>(json!({ "item": item }))
    },
);

// ---------------------------------------------------- revert_library_item

#[derive(serde::Deserialize)]
struct RevertInput {
    id: i64,
    sequence: i32,
}

impl OpenApiSchema for RevertInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("id", Schema::integer())
            .property("sequence", Schema::integer().description("the revision to restore (get_library_item lists them)"))
            .required(["id", "sequence"])
    }
}

rustango::register_mcp_tool!(
    "revert_library_item",
    "Restore a library item to one of its revisions, as History → Revert \
     does in the admin. The revert is itself recorded as a new revision. \
     A form's restored schema is live at once, like the admin's revert. \
     Needs library edit rights.",
    RevertInput,
    |ctx: McpContext, input: RevertInput| async move {
        let actor = require_actor(&ctx).await?;
        library_item(&ctx, &actor, input.id, "edit").await?;
        let s = content_ops::revert_snippet(&ctx.pool, input.id, input.sequence, Some(actor.id))
            .await
            .map_err(internal)?
            .ok_or_else(|| {
                McpError::invalid_params(format!(
                    "item {} has no revision {} — get_library_item lists its revisions",
                    input.id, input.sequence
                ))
            })?;
        Ok::<_, McpError>(json!({
            "ok": true,
            "action": "reverted",
            "item": { "id": input.id, "type_name": s.type_name, "slug": s.slug, "title": s.title },
            "sequence": input.sequence,
        }))
    },
);

// ------------------------------------------------------------- list_forms

#[derive(serde::Deserialize)]
struct PageInput {
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    offset: Option<usize>,
}

impl OpenApiSchema for PageInput {
    fn openapi_schema() -> Schema {
        paging(Schema::object())
    }
}

rustango::register_mcp_tool!(
    "list_forms",
    "List forms as the admin's Forms screen does: field count, submission \
     count, latest submission, and whether the draft has unpublished \
     changes; newest edited first, deleted forms last (`deleted`: gone \
     from the site, submissions still readable). Build or change a form with \
     upsert_snippet (type_name `form`), then publish_form. Needs library \
     view rights.",
    PageInput,
    |ctx: McpContext, input: PageInput| async move {
        let actor = require_actor(&ctx).await?;
        require_codename(&ctx.pool, &actor, LIBRARY_VIEW).await?;
        let rows = content_ops::forms_list_rows(&ctx.pool).await.map_err(internal)?;
        let (limit, offset) = window(input.limit, input.offset);
        let total = rows.len();
        let forms: Vec<Value> = rows.into_iter().skip(offset).take(limit).collect();
        Ok::<_, McpError>(json!({ "forms": forms, "total": total, "offset": offset }))
    },
);

// ----------------------------------------------------------- publish_form

#[derive(serde::Deserialize)]
struct FormIdInput {
    form_id: i64,
}

impl OpenApiSchema for FormIdInput {
    fn openapi_schema() -> Schema {
        Schema::object().property("form_id", Schema::integer()).required(["form_id"])
    }
}

rustango::register_mcp_tool!(
    "publish_form",
    "Publish a form's draft: visitors get the form as last saved by \
     upsert_snippet or the builder. A revision is recorded. Needs library \
     edit rights.",
    FormIdInput,
    |ctx: McpContext, input: FormIdInput| async move {
        let actor = require_actor(&ctx).await?;
        require_library(&ctx, &actor, "form", "edit").await?;
        let mut s = content_ops::form_snippet(&ctx.pool, input.form_id)
            .await
            .map_err(|e| form_lookup_error(e, input.form_id))?;
        type_allows(&s, true)?;
        let draft = crate::forms::schema::parse_draft(&s.data);
        let warnings = crate::forms::schema::validate(&draft);
        content_ops::publish_form(&ctx.pool, &mut s, draft, Some(actor.id)).await.map_err(internal)?;
        Ok::<_, McpError>(json!({
            "ok": true,
            "action": "published",
            "form": { "id": input.form_id, "title": s.title, "slug": s.slug },
            "warnings": warnings,
        }))
    },
);

// -------------------------------------------------- list_form_submissions

#[derive(serde::Deserialize)]
struct SubmissionsInput {
    form_id: i64,
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    offset: Option<usize>,
}

impl OpenApiSchema for SubmissionsInput {
    fn openapi_schema() -> Schema {
        paging(Schema::object().property("form_id", Schema::integer())).required(["form_id"])
    }
}

rustango::register_mcp_tool!(
    "list_form_submissions",
    "Read what visitors sent through a form, newest first, paged. Answers \
     are keyed by field; an uploaded file is its name and the admin link \
     that downloads it (a signed-in admin user opens it). Submissions are \
     personal data: needs the same right as the admin's submissions \
     screen (`cms_library.view`).",
    SubmissionsInput,
    |ctx: McpContext, input: SubmissionsInput| async move {
        let actor = require_actor(&ctx).await?;
        require_codename(&ctx.pool, &actor, LIBRARY_VIEW).await?;
        let (limit, offset) = window(input.limit, input.offset);
        let total = content_ops::count_submissions(&ctx.pool, input.form_id).await.map_err(internal)?;
        let to_i64 = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
        let subs = content_ops::form_submissions(&ctx.pool, input.form_id, Some((to_i64(limit), to_i64(offset))))
            .await
            .map_err(|e| form_lookup_error(e, input.form_id))?;
        type_allows(&subs.form, false)?;
        let submissions: Vec<Value> = subs
            .entries
            .iter()
            .map(|e| {
                let answers: serde_json::Map<String, Value> = subs
                    .columns
                    .iter()
                    .map(|(key, _)| {
                        let v = content_ops::submission_cell(&e.data_json, key);
                        let answer = if subs.file_keys.contains(key) && !v.is_empty() {
                            let (name, url) = content_ops::submission_file(input.form_id, &v);
                            json!({ "file": name, "url": url })
                        } else {
                            json!(v)
                        };
                        (key.clone(), answer)
                    })
                    .collect();
                json!({
                    "id": e.id.get().copied(),
                    "submitted_at": e.submitted_at.get().map(|t| t.to_rfc3339()),
                    "locale": e.locale,
                    "ip": e.ip,
                    "source_page": (e.source_page_id != 0).then(|| json!({
                        "id": e.source_page_id,
                        "url": subs.page_urls.get(&e.source_page_id),
                    })),
                    "answers": answers,
                })
            })
            .collect();
        let columns: Vec<Value> =
            subs.columns.iter().map(|(key, label)| json!({ "key": key, "label": label })).collect();
        Ok::<_, McpError>(json!({
            "form": { "id": input.form_id, "title": subs.form.title },
            "columns": columns,
            "submissions": submissions,
            "total": total,
            "offset": offset,
        }))
    },
);

// -------------------------------------------------------- list_taxonomies

#[derive(serde::Deserialize)]
struct TaxonomiesInput {
    #[serde(default)]
    taxonomy: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    offset: Option<usize>,
}

impl OpenApiSchema for TaxonomiesInput {
    fn openapi_schema() -> Schema {
        paging(Schema::object().property(
            "taxonomy",
            Schema::string().description("a vocabulary's slug: also list its categories, in tree order"),
        ))
    }
}

fn category_json(c: &Category) -> Value {
    json!({
        "id": c.id.get().copied(),
        "name": c.name,
        "slug": c.slug,
        "description": c.description,
        "parent_id": c.parent_id,
        "depth": c.depth,
    })
}

rustango::register_mcp_tool!(
    "list_taxonomies",
    "List the category vocabularies (slug, name, whether categories nest, \
     how many it holds). Name one in `taxonomy` to also get its \
     categories in tree order, paged; their ids are what \
     set_page_categories takes.",
    TaxonomiesInput,
    |ctx: McpContext, input: TaxonomiesInput| async move {
        let actor = require_actor(&ctx).await?;
        require_codename(&ctx.pool, &actor, CATEGORY_VIEW).await?;
        let taxes = crate::category::taxonomies(&ctx.pool).await.map_err(McpError::from)?;
        let mut out = Vec::with_capacity(taxes.len());
        for t in &taxes {
            let count = Category::objects()
                .where_(Category::taxonomy_id.eq(t.id.get().copied().unwrap_or_default()))
                .count(&ctx.pool)
                .await
                .map_err(McpError::from)?;
            out.push(json!({
                "slug": t.slug,
                "name": t.verbose_name,
                "description": t.description,
                "hierarchical": t.hierarchical,
                "max_depth": t.max_depth,
                "categories": count,
            }));
        }
        let mut result = json!({ "taxonomies": out });
        if let Some(slug) = input.taxonomy.as_deref().filter(|s| !s.is_empty()) {
            let tax = taxes.iter().find(|t| t.slug == slug).ok_or_else(|| {
                McpError::invalid_params(format!("no taxonomy `{slug}` — the list above names them"))
            })?;
            let (limit, offset) = window(input.limit, input.offset);
            let cats: Vec<Category> = Category::objects()
                .where_(Category::taxonomy_id.eq(tax.id.get().copied().unwrap_or_default()))
                .order_by(&[("path", false)])
                .limit(i64::try_from(limit).unwrap_or(i64::MAX))
                .offset(i64::try_from(offset).unwrap_or(i64::MAX))
                .fetch(&ctx.pool)
                .await
                .map_err(McpError::from)?;
            result["categories"] = Value::Array(cats.iter().map(category_json).collect());
            result["offset"] = json!(offset);
        }
        Ok::<_, McpError>(result)
    },
);

// -------------------------------------------------------- upsert_category

/// Absent keeps the parent; `null` moves to the top level.
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<i64>>, D::Error> {
    Option::<i64>::deserialize(d).map(Some)
}

#[derive(serde::Deserialize)]
struct UpsertCategoryInput {
    taxonomy: String,
    #[serde(default)]
    id: Option<i64>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    slug: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default, deserialize_with = "present")]
    parent_id: Option<Option<i64>>,
}

impl OpenApiSchema for UpsertCategoryInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("taxonomy", Schema::string().description("the vocabulary's slug (list_taxonomies)"))
            .property("id", Schema::integer().description("omit to create; set to update"))
            .property("name", Schema::string().description("required when creating"))
            .property("slug", Schema::string().description("blank derives it from the name"))
            .property("description", Schema::string())
            .property(
                "parent_id",
                Schema::integer().description("nest under this category (nesting vocabularies only); null for the top level"),
            )
            .required(["taxonomy"])
    }
}

rustango::register_mcp_tool!(
    "upsert_category",
    "Create a category in a vocabulary, or change one (partial: \
     unmentioned fields are kept). Refused like the admin refuses: a slug \
     a sibling already uses, a parent in a flat vocabulary, too deep a \
     tree, or a move under its own descendant.",
    UpsertCategoryInput,
    |ctx: McpContext, input: UpsertCategoryInput| async move {
        let actor = require_actor(&ctx).await?;
        let needs = if input.id.is_some() { "cms_page.edit" } else { "cms_page.add" };
        require_codename(&ctx.pool, &actor, needs).await?;
        let tax = content_ops::taxonomy(&ctx.pool, &input.taxonomy)
            .await
            .map_err(|e| McpError::invalid_params(format!("{e} — list_taxonomies names them")))?;
        let tid = tax.id.get().copied().unwrap_or_default();
        let refused = |r: CategoryRefusal| match r {
            CategoryRefusal::NameRequired => McpError::invalid_params("a category needs a name"),
            CategoryRefusal::Invalid(e) => McpError::invalid_params(e.to_string()),
        };
        let (cat, action) = match input.id {
            None => {
                let new = NewCategory {
                    name: input.name.unwrap_or_default().trim().to_owned(),
                    slug: input.slug.unwrap_or_default(),
                    description: input.description.unwrap_or_default(),
                    featured_image_id: None,
                    thumbnail_id: None,
                    parent_id: input.parent_id.flatten(),
                };
                (content_ops::create_category(&ctx.pool, &tax, new).await.map_err(refused)?, "created")
            }
            Some(id) => {
                let current = Category::objects()
                    .where_(Category::id.eq(id))
                    .where_(Category::taxonomy_id.eq(tid))
                    .first(&ctx.pool)
                    .await
                    .map_err(McpError::from)?
                    .ok_or_else(|| {
                        McpError::invalid_params(format!("no category {id} in `{}`", input.taxonomy))
                    })?;
                let new = NewCategory {
                    name: input.name.map_or_else(|| current.name.clone(), |n| n.trim().to_owned()),
                    slug: input.slug.unwrap_or_else(|| current.slug.clone()),
                    description: input.description.unwrap_or_else(|| current.description.clone()),
                    featured_image_id: current.featured_image_id,
                    thumbnail_id: current.thumbnail_id,
                    parent_id: input.parent_id.unwrap_or(current.parent_id),
                };
                (content_ops::update_category(&ctx.pool, &tax, id, new, None).await.map_err(refused)?, "updated")
            }
        };
        Ok::<_, McpError>(json!({ "ok": true, "action": action, "category": category_json(&cat) }))
    },
);

// ---------------------------------------------------- set_page_categories

#[derive(serde::Deserialize)]
struct SetPageCategoriesInput {
    page_id: i64,
    category_ids: Vec<i64>,
    #[serde(default)]
    taxonomy: Option<String>,
}

impl OpenApiSchema for SetPageCategoriesInput {
    fn openapi_schema() -> Schema {
        Schema::object()
            .property("page_id", Schema::integer())
            .property(
                "category_ids",
                Schema::array_of(Schema::integer()).description("the page's categories, in order; empty clears them"),
            )
            .property(
                "taxonomy",
                Schema::string().description(
                    "only replace this vocabulary's categories and keep the others; \
                     omitted, the list replaces the page's categories in every vocabulary",
                ),
            )
            .required(["page_id", "category_ids"])
    }
}

rustango::register_mcp_tool!(
    "set_page_categories",
    "File a page under categories, as the page editor's Categories panel \
     does: the save runs the editor's pipeline (revision, lock and review \
     rules). Needs the edit right on the page.",
    SetPageCategoriesInput,
    |ctx: McpContext, input: SetPageCategoriesInput| async move {
        use crate::category::assign::PageCategory;
        let actor = require_actor(&ctx).await?;
        require_page_action(&ctx.pool, &actor, input.page_id, Action::Edit).await?;
        let page = crate::page::Page::objects()
            .where_(crate::page::Page::id.eq(input.page_id))
            .first(&ctx.pool)
            .await
            .map_err(McpError::from)?
            .ok_or_else(|| McpError::invalid_params(format!("page {} not found", input.page_id)))?;

        let tax = match input.taxonomy.as_deref().filter(|s| !s.is_empty()) {
            Some(slug) => Some(
                content_ops::taxonomy(&ctx.pool, slug)
                    .await
                    .map_err(|e| McpError::invalid_params(format!("{e} — list_taxonomies names them")))?,
            ),
            None => None,
        };
        let tax_id = tax.as_ref().and_then(|t| t.id.get().copied());
        // The editor drops ids that aren't categories; an agent is told.
        let found: Vec<Category> = if input.category_ids.is_empty() {
            Vec::new()
        } else {
            Category::objects()
                .where_(Category::id.is_in(input.category_ids.clone()))
                .fetch(&ctx.pool)
                .await
                .map_err(McpError::from)?
        };
        let unknown: Vec<String> = input
            .category_ids
            .iter()
            .filter(|id| !found.iter().any(|c| c.id.get() == Some(*id) && tax_id.map_or(true, |t| c.taxonomy_id == t)))
            .map(ToString::to_string)
            .collect();
        if !unknown.is_empty() {
            return Err(McpError::invalid_params(format!(
                "not categories{}: {} — list_taxonomies lists them",
                input.taxonomy.as_deref().map(|t| format!(" of `{t}`")).unwrap_or_default(),
                unknown.join(", ")
            )));
        }
        let mut seen = std::collections::HashSet::new();
        let mut ids: Vec<i64> = input.category_ids.iter().copied().filter(|id| seen.insert(*id)).collect();
        if let Some(tid) = tax_id {
            // Keep the other vocabularies' categories.
            let mut others: Vec<PageCategory> = PageCategory::objects()
                .where_(PageCategory::page_id.eq(input.page_id))
                .where_(PageCategory::taxonomy_id.ne(tid))
                .fetch(&ctx.pool)
                .await
                .map_err(McpError::from)?;
            others.sort_by_key(|r| (r.taxonomy_id, r.sort_order));
            ids.extend(others.into_iter().map(|r| r.category_id));
        }

        let mut form = crate::page_form::prefill(&ctx.pool, &page).await;
        form.insert(crate::category::assign::FORM_KEY.to_owned(), json!(ids).to_string());
        let outcome = super::tools_write::run_page_edit(&ctx, &actor, input.page_id, &form).await?;
        let mut out = super::tools_write::edit_result(&outcome, "categorised");
        out["category_ids"] = json!(ids);
        Ok::<_, McpError>(out)
    },
);
