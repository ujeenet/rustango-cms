//! Page-type and page structure changes shared by the admin screens and
//! the MCP tools (#978): create and update an admin-made page type, move a
//! page onto another type, delete a page. Each returns a refusal the
//! caller renders in its own shape; nothing is written when refused.

use crate::log_err::LogErr as _;
use rustango::core::Column as _;
use rustango::sql::{CounterPool as _, FetcherPool as _};

use super::AdminError;
use crate::page::Page;
use crate::page_type::find_handler;
use crate::page_type_model::PageType;

/// The settings of an admin-made page type, as the page-type form posts
/// them.
pub(crate) struct PageTypeInput<'a> {
    pub verbose_name: &'a str,
    /// Blank derives the identifier from the name. Ignored on update.
    pub type_name: &'a str,
    pub allowed_parents: Vec<String>,
    pub allowed_children: Vec<String>,
    /// `auto | html | api`. Ignored on update.
    pub view_mode: &'a str,
    /// Workflow name, empty to publish directly.
    pub workflow: &'a str,
}

fn type_list(items: &[String]) -> serde_json::Value {
    serde_json::Value::Array(
        items
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| serde_json::Value::String(s.to_owned()))
            .collect(),
    )
}

/// Create an admin-made page type with an empty draft schema. `Err(msg)`
/// is the validation message the form shows.
pub(crate) async fn create_page_type(
    pool: &rustango::sql::Pool,
    input: &PageTypeInput<'_>,
    created_by: Option<i64>,
) -> Result<Result<PageType, String>, AdminError> {
    // Blank identifier derives from the name — `slugify_key` is a FIELD-key
    // slugifier whose empty-input fallback is the literal "field".
    let ident_src = if input.type_name.trim().is_empty() { input.verbose_name } else { input.type_name };
    let slug = crate::forms::schema::slugify_key(ident_src);
    if input.verbose_name.trim().is_empty() {
        return Ok(Err("Name is required.".to_owned()));
    }
    if !crate::forms::schema::is_valid_key(&slug) {
        return Ok(Err(
            "Identifier is invalid — use letters/digits/underscores, starting with a letter.".to_owned(),
        ));
    }
    if PageType::objects().where_(PageType::type_name.eq(slug.clone())).first(pool).await?.is_some()
        || find_handler(&slug).is_some()
    {
        return Ok(Err(format!("A page type with identifier `{slug}` already exists.")));
    }
    // An API type has no HTML representation, so it gets the blank
    // template sentinel rather than the generic schema template —
    // otherwise `page_view::resolve_kind` would never reach the JSON branch.
    let view_mode = crate::page_view::PageViewMode::parse(input.view_mode);
    let default_template = if view_mode == crate::page_view::PageViewMode::Api {
        String::new()
    } else {
        crate::page_builder::DEFAULT_SCHEMA_TEMPLATE.to_owned()
    };
    let mut row = PageType {
        id: rustango::sql::Auto::Unset,
        app_label: "cms_ui".to_owned(),
        type_name: slug,
        verbose_name: input.verbose_name.trim().to_owned(),
        default_template,
        view_mode: view_mode.as_str().to_owned(),
        is_creatable: true,
        allowed_parent_types: type_list(&input.allowed_parents),
        allowed_child_types: type_list(&input.allowed_children),
        workflow: input.workflow.trim().to_owned(),
        created_at: rustango::sql::Auto::Unset,
        updated_at: rustango::sql::Auto::Unset,
    };
    row.insert(pool).await?;
    // Seed an empty draft schema so the builder opens cleanly.
    crate::page_builder::model::save_draft(
        pool,
        row.id.get().copied().unwrap_or_default(),
        serde_json::json!({ "nodes": [] }),
        created_by,
    )
    .await
    .log_warn("empty builder draft not seeded");
    Ok(Ok(row))
}

/// An admin-made page type by id; `None` for a missing or code type, whose
/// settings are re-seeded from its handler at every boot.
pub(crate) async fn ui_page_type(pool: &rustango::sql::Pool, id: i64) -> Result<Option<PageType>, AdminError> {
    Ok(PageType::objects()
        .where_(PageType::id.eq(id))
        .first(pool)
        .await?
        .filter(|t| find_handler(&t.type_name).is_none()))
}

/// Save an admin-made type's name, parent/child rules and workflow. The
/// identifier and view mode don't change. `Ok(Err)` is a validation
/// message; a code type is `NotFound`.
pub(crate) async fn update_page_type(
    pool: &rustango::sql::Pool,
    id: i64,
    input: &PageTypeInput<'_>,
) -> Result<Result<PageType, String>, AdminError> {
    let Some(mut pt) = ui_page_type(pool, id).await? else {
        return Err(AdminError::NotFound(id));
    };
    if input.verbose_name.trim().is_empty() {
        return Ok(Err("Name is required.".to_owned()));
    }
    pt.verbose_name = input.verbose_name.trim().to_owned();
    pt.allowed_parent_types = type_list(&input.allowed_parents);
    pt.allowed_child_types = type_list(&input.allowed_children);
    pt.workflow = input.workflow.trim().to_owned();
    pt.save(pool).await?;
    Ok(Ok(pt))
}

/// What [`change_page_type`] did.
pub(crate) struct TypeChanged {
    pub from: String,
    pub to: String,
    /// Fields the old type stored that the page no longer has.
    pub dropped: Vec<String>,
}

/// Move a page onto another page type, keeping its id, URL, template
/// override, revisions and log. The new type must fit under the page's
/// parent and accept its children. The old type's extension fields and
/// builder values go; `dropped` names them. Refused (`Ok(Err)`) when a
/// placement rule breaks or the old type can't remove its stored row.
pub(crate) async fn change_page_type(
    pool: &rustango::sql::Pool,
    tenant: &rustango::core::tenant::TenantSlug,
    invalidator: &std::sync::Arc<dyn crate::cache_invalidate::PageCacheInvalidator>,
    page_id: i64,
    new_type_name: &str,
    actor_id: Option<i64>,
) -> Result<Result<TypeChanged, String>, AdminError> {
    let mut page = Page::objects()
        .where_(Page::id.eq(page_id))
        .first(pool)
        .await?
        .ok_or(AdminError::NotFound(page_id))?;
    let Some(new_type) = PageType::objects().where_(PageType::type_name.eq(new_type_name.to_owned())).first(pool).await?
    else {
        return Ok(Err(format!("no page type `{new_type_name}`")));
    };
    let new_type_id = new_type.id.get().copied().unwrap_or_default();
    let old_type = PageType::objects().where_(PageType::id.eq(page.page_type_id)).first(pool).await?;
    let old_name = old_type.as_ref().map_or_else(String::new, |t| t.type_name.clone());
    if new_type_id == page.page_type_id {
        return Ok(Err(format!("the page is already a `{new_type_name}`")));
    }
    if !new_type.is_creatable {
        return Ok(Err(format!("`{new_type_name}` pages can't be created by editors")));
    }
    // Placement: under the parent, and above every child.
    match page.parent_id {
        Some(parent_id) => {
            let parent = Page::objects()
                .where_(Page::id.eq(parent_id))
                .first(pool)
                .await?
                .ok_or(AdminError::NotFound(parent_id))?;
            if let Err(e) = crate::tree_ops::validate_child_placement(pool, parent.page_type_id, new_type_id).await {
                return Ok(Err(e.to_string()));
            }
        }
        None => {
            if !new_type.allowed_parents().is_empty() {
                return Ok(Err(format!(
                    "`{new_type_name}` pages can only sit under {}, not at the top of the tree",
                    new_type.allowed_parents().join(", ")
                )));
            }
        }
    }
    let children: Vec<Page> = Page::objects().where_(Page::parent_id.eq(page_id)).fetch(pool).await?;
    let mut seen = std::collections::HashSet::new();
    for child in &children {
        if seen.insert(child.page_type_id) {
            if let Err(e) = crate::tree_ops::validate_child_placement(pool, new_type_id, child.page_type_id).await {
                return Ok(Err(format!("a child page would no longer fit: {e}")));
            }
        }
    }
    // The old type's stored values, named for the result.
    let mut dropped: Vec<String> = Vec::new();
    let old_handler = find_handler(&old_name);
    if let Some(h) = &old_handler {
        if let serde_json::Value::Object(map) = h.load_extension(pool, page_id).await? {
            dropped.extend(map.into_iter().filter(|(k, v)| k != "id" && k != "page_id" && !v.is_null()).map(|(k, _)| k));
        }
        if !h.drop_extension(pool, page_id).await? {
            return Ok(Err(format!(
                "`{old_name}` keeps data for this page it can't remove; change the type in code or delete the page"
            )));
        }
    }
    if let Some(data) = crate::page_builder::model::data_for_page(pool, page_id).await? {
        if let serde_json::Value::Object(map) = &data.data {
            dropped.extend(map.keys().map(|k| format!("builder.{k}")));
        }
        data.delete(pool).await?;
    }
    page.page_type_id = new_type_id;
    page.save(pool).await?;
    crate::page_log::record_or_warn(
        pool,
        page_id,
        crate::page_log::ACTION_EDIT,
        actor_id,
        format!("Changed type from “{old_name}” to “{new_type_name}”."),
        Some(serde_json::json!({ "from": old_name, "to": new_type_name, "dropped": dropped })),
    )
    .await;
    crate::cache_invalidate::purge_everywhere(pool, invalidator.clone(), tenant.clone(), vec![page.url_path.clone()]).await;
    Ok(Ok(TypeChanged { from: old_name, to: new_type_name.to_owned(), dropped }))
}

/// Why [`delete_page`] refused.
pub(crate) enum DeleteRefusal {
    Archived { title: String },
    HasChildren { title: String, count: usize },
    ServesHosts { title: String, hosts: String },
}

/// What [`delete_page`] did.
pub(crate) struct PageDeleted {
    pub title: String,
    /// Aliases of the page promoted to standalone pages.
    pub promoted_aliases: usize,
}

/// An alias as the page of its own it becomes when its source is deleted.
pub(crate) struct Promoted {
    pub page: Page,
    /// Who may see it, when its own rules would let more people in than the
    /// source's did.
    restriction: Option<crate::view_restriction::PageViewRestriction>,
}

impl Promoted {
    /// Save it in the transaction that deletes the source.
    pub(crate) async fn save_tx(mut self, tx: &mut rustango::sql::PoolTx<'_>) -> Result<(), rustango::sql::ExecError> {
        self.page.save_tx(tx).await?;
        if let Some(mut rule) = self.restriction {
            rule.save_tx(tx).await?;
        }
        Ok(())
    }
}

/// The rule to store on `alias` so that nobody the source kept out gets in.
async fn restriction_to_keep(
    pool: &rustango::sql::Pool,
    source: &Page,
    alias: &Page,
) -> Result<Option<crate::view_restriction::PageViewRestriction>, AdminError> {
    use crate::view_restriction::{direct_for_page, effective_or_type_for_page, RestrictionKind};
    use rustango::sql::Auto;
    let Some(mut rule) = effective_or_type_for_page(pool, source).await? else {
        return Ok(None);
    };
    if let Some(own) = effective_or_type_for_page(pool, alias).await? {
        let same = own.kind == rule.kind
            && own.password_hash == rule.password_hash
            && own.group_ids == rule.group_ids
            && own.codenames == rule.codenames;
        // Whatever the alias asks for keeps out as many as a plain sign-in.
        if same || rule.kind == RestrictionKind::Login.as_str() {
            return Ok(None);
        }
    }
    let id = alias.id.get().copied().unwrap_or_default();
    let stored = direct_for_page(pool, id).await?;
    rule.id = stored.as_ref().map_or(Auto::Unset, |r| r.id.clone());
    rule.created_at = stored.map_or(Auto::Unset, |r| r.created_at);
    rule.updated_at = Auto::Unset;
    rule.page_id = id;
    Ok(Some(rule))
}

/// The aliases of `source` as the standalone pages they become when it is
/// deleted: its content and translations are copied to each now, the
/// returned rows are for the caller to save in the delete's transaction.
pub(crate) async fn promoted_aliases(
    pool: &rustango::sql::Pool,
    source: &Page,
) -> Result<Vec<Promoted>, AdminError> {
    use crate::translation::Translation;
    let id = source.id.get().copied().unwrap_or_default();
    let aliases: Vec<Page> = Page::objects().where_(Page::alias_of.eq(id)).fetch(pool).await?;
    let mut promoted = Vec::with_capacity(aliases.len());
    if aliases.is_empty() {
        return Ok(promoted);
    }
    let page_type = PageType::objects().where_(PageType::id.eq(source.page_type_id)).first(pool).await?;
    let form = crate::page_form::prefill(pool, source).await;
    for mut alias in aliases {
        // An alias renders its source until the delete commits, so this
        // copy shows nowhere before then.
        let alias_id = alias.id.get().copied().unwrap_or_default();
        super::handlers::save_type_content(pool, page_type.as_ref(), source.page_type_id, alias_id, &form).await?;
        for own in Translation::objects().where_(Translation::page_id.eq(alias_id)).fetch(pool).await? {
            own.delete(pool).await?;
        }
        super::page_lifecycle::copy_translations(pool, id, alias_id).await?;
        alias.alias_of = None;
        alias.page_type_id = source.page_type_id;
        alias.title = source.title.clone();
        alias.seo_title = source.seo_title.clone();
        alias.seo_description = source.seo_description.clone();
        alias.og_title = source.og_title.clone();
        alias.og_description = source.og_description.clone();
        alias.og_image_media_id = source.og_image_media_id;
        alias.template_override = source.template_override.clone();
        alias.status = source.status.clone();
        alias.published_at = source.published_at;
        alias.last_published_at = source.last_published_at;
        alias.go_live_at = source.go_live_at;
        alias.expire_at = source.expire_at;
        alias.theme_id = source.theme_id;
        alias.show_in_menus = source.show_in_menus;
        alias.robots_index = source.robots_index;
        alias.sitemap_priority = source.sitemap_priority;
        alias.twitter_card = source.twitter_card.clone();
        // The copies stay as private as the source was.
        let restriction = restriction_to_keep(pool, source, &alias).await?;
        promoted.push(Promoted { page: alias, restriction });
    }
    Ok(promoted)
}

/// Delete a page: refused while archived, with children, or as the root a
/// hostname serves. Aliases become standalone pages with the source's
/// last content; linked redirect rules are disabled.
pub(crate) async fn delete_page(
    pool: &rustango::sql::Pool,
    tenant: &rustango::core::tenant::TenantSlug,
    invalidator: &std::sync::Arc<dyn crate::cache_invalidate::PageCacheInvalidator>,
    id: i64,
) -> Result<Result<PageDeleted, DeleteRefusal>, AdminError> {
    let page = Page::objects().where_(Page::id.eq(id)).first(pool).await?.ok_or(AdminError::NotFound(id))?;
    // #556 — archive is a preservation lock, not a step toward removal.
    if page.status == crate::page::PageStatus::Archived.as_str() {
        return Ok(Err(DeleteRefusal::Archived { title: page.title }));
    }
    let child_count = Page::objects().where_(Page::parent_id.eq(id)).count(pool).await?;
    if child_count > 0 {
        return Ok(Err(DeleteRefusal::HasChildren {
            title: page.title,
            count: usize::try_from(child_count).unwrap_or(usize::MAX),
        }));
    }
    // A hostname pointing at this root has a foreign key to it; refuse
    // with the names rather than letting a live domain fall back to
    // another site.
    let serving_hosts = crate::site::hosts_for_root(pool, id).await?;
    if !serving_hosts.is_empty() {
        return Ok(Err(DeleteRefusal::ServesHosts { title: page.title, hosts: serving_hosts.join(", ") }));
    }
    // #75 — promote aliases to standalone pages with a snapshot of the
    // source's content, so their URLs keep rendering.
    let aliases = promoted_aliases(pool, &page).await?;
    let promoted_aliases = aliases.len();
    let title = page.title.clone();
    let mut purge_urls = vec![page.url_path.clone()];
    purge_urls.extend(aliases.iter().map(|a| a.page.url_path.clone()));
    let purge_invalidator = invalidator.clone();
    let purge_tenant = tenant.clone();
    let purge_pool = pool.clone();
    // #317 — alias promotion + the delete in one block; the cache purge
    // fires only once the delete commits.
    rustango::atomic!(pool, |tx| {
        let mut guard = tx.lock().await?;
        let tx = &mut *guard;
        for alias in aliases {
            alias.save_tx(tx).await?;
        }
        // Revisions, tags, logs… point at the page with no ON DELETE
        // action; clear them first or the delete fails.
        crate::page_delete::clear_page_references_tx(tx, id).await?;
        page.delete_tx(tx).await?;
        crate::cache_invalidate::purge_everywhere_on_commit(&purge_pool, purge_invalidator, purge_tenant, purge_urls);
        Ok::<_, rustango::sql::ExecError>(())
    })
    .await?;
    // #408 — drop the page from the external search index.
    crate::task_queue::remove_page_search(&tenant.slug, id).await;
    // #553 — redirect rules linked to this page must not keep serving.
    if let Err(e) = crate::redirect::disable_for_page(pool, id, &format!("Linked page “{title}” was deleted")).await {
        tracing::warn!(page_id = id, error = %e, "failed to disable redirects for deleted page");
    }
    Ok(Ok(PageDeleted { title, promoted_aliases }))
}
