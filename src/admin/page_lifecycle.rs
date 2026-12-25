//! A page's life after it is created, shared by the admin screens and the
//! MCP tools (#981): move it in the tree, clone it, revert it to a
//! revision, set who can view it, mint a preview link. Each returns a
//! refusal the caller renders in its own shape; nothing is written when
//! refused.

use crate::log_err::LogErr as _;
use rustango::core::Column as _;
use rustango::sql::FetcherPool as _;

use super::{AdminError, PageEditActor, PageEditRefusal};
use crate::page::Page;
use crate::tree_ops::TreeError;
use crate::view_restriction::{PageViewRestriction, RestrictionKind};

/// How long a preview token stays valid: long enough for an editor to
/// click through and iterate, short enough that a URL pasted into a chat
/// stops working before it becomes a way in.
pub(crate) const PREVIEW_TOKEN_TTL_SECS: i64 = 3600;

// ------------------------------------------------------------------ move

/// Why [`move_page`] refused.
pub(crate) enum MoveRefusal {
    /// The new parent doesn't exist.
    ParentMissing(i64),
    /// Under itself or a descendant, a placement rule refuses, or a page
    /// there already uses the slug.
    Tree(TreeError),
    /// The page's type names the parents it may live under, so it can't
    /// be a root.
    NotAtRoot { type_name: String, parents: Vec<String> },
    /// It would leave the restriction of a page above it, and the mover
    /// may not publish it.
    LeavesPrivacy,
}

impl std::fmt::Display for MoveRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ParentMissing(pid) => write!(f, "page {pid} not found"),
            Self::Tree(e) => e.fmt(f),
            Self::NotAtRoot { type_name, parents } => write!(
                f,
                "`{type_name}` can't be a root page — it may only be created under: {}",
                parents.join(", ")
            ),
            Self::LeavesPrivacy => {
                f.write_str("more people could see it there, and only people who can publish the page may do that")
            }
        }
    }
}

/// Whether `actor` may let more people see page `id`: opening a private
/// page is a kind of publishing. `None` (no session) may not.
pub(crate) async fn may_open(pool: &rustango::sql::Pool, id: i64, actor: Option<(i64, bool)>) -> bool {
    let Some((uid, is_superuser)) = actor else { return false };
    let publish = super::route_perms::Requirement {
        codename: "cms_page.publish".to_owned(),
        page: Some((id, crate::permissions::Action::Publish)),
    };
    super::route_perms::allows_id(pool, uid, is_superuser, &publish).await
}

/// Why `actor` may not move `page` under `parent`: the page is private only
/// through a page above it, and the new place doesn't keep as many out.
pub(crate) async fn privacy_move_refusal(
    pool: &rustango::sql::Pool,
    page: &Page,
    parent: Option<&Page>,
    actor: Option<(i64, bool)>,
) -> Result<Option<MoveRefusal>, AdminError> {
    use crate::view_restriction::effective_for_page;
    let id = page.id.get().copied().unwrap_or_default();
    let Some(now) = effective_for_page(pool, page).await? else { return Ok(None) };
    if now.page_id == id {
        // Its own rule moves with it.
        return Ok(None);
    }
    let then = match parent {
        Some(p) => effective_for_page(pool, p).await?,
        None => None,
    };
    let kept = then.is_some_and(|then| {
        now.kind == RestrictionKind::Login.as_str()
            || (then.kind == now.kind
                && then.password_hash == now.password_hash
                && then.group_ids == now.group_ids
                && then.codenames == now.codenames)
    });
    if kept || may_open(pool, id, actor).await {
        return Ok(None);
    }
    Ok(Some(MoveRefusal::LeavesPrivacy))
}

/// #614 — the rule a new root page gets: a type that names its parents
/// can't sit at the root.
pub(crate) async fn root_refusal(
    pool: &rustango::sql::Pool,
    page: &Page,
) -> Result<Option<MoveRefusal>, AdminError> {
    let pt = crate::page_type_model::PageType::objects()
        .where_(crate::page_type_model::PageType::id.eq(page.page_type_id))
        .first(pool)
        .await?;
    Ok(pt.and_then(|pt| {
        let parents = pt.allowed_parents();
        (!parents.is_empty()).then_some(MoveRefusal::NotAtRoot { type_name: pt.type_name, parents })
    }))
}

/// What [`move_page`] did.
pub(crate) struct Moved {
    pub page: Page,
    pub old_url_path: String,
}

/// Move page `id` and its subtree under `new_parent` (`None`: to the
/// root), with the placement rules a new page gets. Purges the old and
/// new URLs of the page and every descendant, and logs the move. `actor` is
/// the user's id and whether they are a superuser.
pub(crate) async fn move_page(
    pool: &rustango::sql::Pool,
    tenant: &rustango::core::tenant::TenantSlug,
    invalidator: &std::sync::Arc<dyn crate::cache_invalidate::PageCacheInvalidator>,
    id: i64,
    new_parent: Option<i64>,
    actor: Option<(i64, bool)>,
) -> Result<Result<Moved, MoveRefusal>, AdminError> {
    let mut page = Page::objects().where_(Page::id.eq(id)).first(pool).await?.ok_or(AdminError::NotFound(id))?;
    let parent = match new_parent {
        Some(pid) => match Page::objects().where_(Page::id.eq(pid)).first(pool).await? {
            Some(p) => Some(p),
            None => return Ok(Err(MoveRefusal::ParentMissing(pid))),
        },
        None => {
            if let Some(refusal) = root_refusal(pool, &page).await? {
                return Ok(Err(refusal));
            }
            None
        }
    };
    if let Some(refusal) = privacy_move_refusal(pool, &page, parent.as_ref(), actor).await? {
        return Ok(Err(refusal));
    }
    let old_url_path = page.url_path.clone();
    let old_descendant_urls: Vec<String> =
        page.descendants(pool).await?.into_iter().map(|d| d.url_path).collect();
    // One transaction moves the tree and its URLs together (#706).
    match page.move_to_pool(pool, parent.as_ref()).await {
        Ok(()) => {}
        Err(e @ (TreeError::CycleAttempt
        | TreeError::DisallowedChildType { .. }
        | TreeError::DisallowedParentType { .. }
        | TreeError::SlugTaken(_))) => return Ok(Err(MoveRefusal::Tree(e))),
        Err(e) => return Err(e.into()),
    }
    let new_url_path = page.url_path.clone();

    // #78 — purge the old and new URL of the page and every descendant,
    // now that the move has committed; detached so the caller isn't
    // blocked on the cache round-trips.
    let mut urls = old_descendant_urls;
    urls.push(old_url_path.clone());
    urls.push(new_url_path.clone());
    urls.extend(page.descendants(pool).await?.into_iter().map(|d| d.url_path));
    let purge_invalidator = invalidator.clone();
    let purge_tenant = tenant.clone();
    let purge_pool = pool.clone();
    tokio::spawn(async move {
        crate::cache_invalidate::purge_everywhere(&purge_pool, purge_invalidator, purge_tenant, urls).await;
    });

    // #192 — audit-log the move.
    crate::page_log::record_or_warn(
        pool,
        id,
        crate::page_log::ACTION_MOVE,
        actor.map(|(id, _)| id),
        format!("Moved “{}” from {old_url_path} to {new_url_path}.", page.title),
        Some(serde_json::json!({
            "old_url_path": old_url_path,
            "new_url_path": new_url_path,
            "new_parent_id": new_parent.unwrap_or(0),
        })),
    )
    .await;
    Ok(Ok(Moved { page, old_url_path }))
}

// ----------------------------------------------------------------- clone

/// Pick a slug not already used by any sibling under `parent_id`.
/// Tries `desired`, then `desired-2`, `desired-3`, … up to 100
/// attempts. Returns the first available one.
pub(crate) async fn unique_sibling_slug(
    pool: &rustango::sql::Pool,
    parent_id: Option<i64>,
    desired: &str,
) -> Result<String, AdminError> {
    let qs = Page::objects().order_by(&[("slug", false)]);
    let siblings: Vec<Page> = match parent_id {
        Some(pid) => qs.where_(Page::parent_id.eq(pid)).fetch(pool).await?,
        None => qs.where_(Page::parent_id.is_null()).fetch(pool).await?,
    };
    let taken: std::collections::HashSet<String> = siblings.into_iter().map(|p| p.slug).collect();
    if !taken.contains(desired) {
        return Ok(desired.to_owned());
    }
    for n in 2..=100 {
        let candidate = format!("{desired}-{n}");
        if !taken.contains(&candidate) {
            return Ok(candidate);
        }
    }
    Err(AdminError::Validation(
        "Could not allocate a unique slug for the clone — over 100 siblings share the same base."
            .to_owned(),
    ))
}

/// What [`clone_page`] made.
pub(crate) struct Cloned {
    pub page: Page,
    pub source_title: String,
}

/// Duplicate page `id` as a draft sibling. The copy carries everything the
/// page stores — core fields (SEO, OG/Twitter, theme, template override),
/// tags, the extension row, inline panels and the page-builder body —
/// because it is saved through the same pipeline as an edit, from the
/// source's [`crate::page_form::prefill`]. The new row:
///
/// - Lives under the same parent as the source.
/// - Title gets a " (copy)" suffix.
/// - Slug gets a "-copy" suffix; on conflict with an existing
///   sibling slug, we suffix `-copy-2`, `-copy-3`, … until unique.
/// - Status forces back to Draft, with no schedule, so editors review
///   before publishing.
/// - Locale-variant pointer cleared (variants stay independent of
///   any single source).
///
/// Subtree clone (source + all descendants) is not supported yet.
pub(crate) async fn clone_page(
    pool: &rustango::sql::Pool,
    tenant: &rustango::core::tenant::TenantSlug,
    invalidator: &std::sync::Arc<dyn crate::cache_invalidate::PageCacheInvalidator>,
    id: i64,
    actor: Option<&PageEditActor>,
) -> Result<Cloned, AdminError> {
    let source = Page::objects().where_(Page::id.eq(id)).first(pool).await?.ok_or(AdminError::NotFound(id))?;

    let title = format!("{} (copy)", source.title);
    // Short enough that saving the copy, which cuts a slug at 60
    // characters, keeps the `-copy-N` suffix.
    let base_slug: String = source.slug.chars().take(50).collect();
    let slug = super::handlers::slugify(&format!("{base_slug}-copy"));
    let slug = unique_sibling_slug(pool, source.parent_id, &slug).await?;

    let new = crate::tree_ops::NewPage::new(source.page_type_id, title, slug)
        .with_status(crate::page::PageStatus::Draft)
        .with_seo(source.seo_title.clone(), source.seo_description.clone());

    let clone = match source.parent_id {
        Some(pid) => {
            let parent =
                Page::objects().where_(Page::id.eq(pid)).first(pool).await?.ok_or(AdminError::NotFound(pid))?;
            Page::create_child_pool(pool, &parent, new).await?
        }
        None => Page::create_root_pool(pool, new).await?,
    };
    let new_id = clone.id.get().copied().unwrap_or_default();

    // Copy the content by saving the source's full form onto the new
    // row: the edit pipeline writes the core fields, tags, extension,
    // inline panels and builder body, and captures the first revision
    // with all of it.
    let mut form = crate::page_form::prefill(pool, &source).await;
    form.insert("title".into(), clone.title.clone());
    form.insert("slug".into(), clone.slug.clone());
    form.insert("status".into(), crate::page::PageStatus::Draft.as_str().to_owned());
    form.remove("go_live_at");
    form.remove("expire_at");
    let saved = super::apply_page_edit(pool, tenant, invalidator, None, "", false, new_id, &form, actor).await?;
    let page = match saved {
        // A copy with nothing beyond its title and slug wrote nothing;
        // it still starts its history with a revision.
        Ok(o) if o.unchanged => {
            crate::revision::capture(pool, &o.page, actor.map(|a| a.id))
                .await
                .log_warn("revision not captured; the history has a gap");
            o.page
        }
        Ok(o) => o.page,
        // A page created a moment ago has no workflow or editor lock.
        Err(_) => {
            return Err(AdminError::Validation(
                "the copy was created but its content could not be saved".to_owned(),
            ));
        }
    };
    // #192 — audit-log the clone on BOTH the new row (so the new
    // page's history shows where it came from) and the source (so
    // the source's history records its descendants).
    copy_translations(pool, id, new_id).await?;
    let actor_id = actor.map(|a| a.id);
    crate::page_log::record_or_warn(
        pool,
        new_id,
        crate::page_log::ACTION_COPY,
        actor_id,
        format!("Cloned from “{}” (page #{id}).", source.title),
        Some(serde_json::json!({ "source_page_id": id })),
    )
    .await;
    crate::page_log::record_or_warn(
        pool,
        id,
        crate::page_log::ACTION_COPY,
        actor_id,
        format!("Cloned to new draft page #{new_id}."),
        Some(serde_json::json!({ "clone_page_id": new_id })),
    )
    .await;
    Ok(Cloned { page, source_title: source.title })
}

/// Give page `to` the translations of `from`. Block paths match: a copied
/// body keeps its blocks' ids.
pub(super) async fn copy_translations(pool: &rustango::sql::Pool, from: i64, to: i64) -> Result<(), AdminError> {
    use crate::translation::Translation;
    for mut row in Translation::objects().where_(Translation::page_id.eq(from)).fetch(pool).await? {
        row.id = rustango::sql::Auto::Unset;
        row.page_id = to;
        row.insert(pool).await?;
    }
    Ok(())
}

// ---------------------------------------------------------------- revert

/// Why [`revert_page`] refused.
pub(crate) enum RevertRefusal {
    /// The revision's snapshot doesn't decode as a page.
    Snapshot(String),
    /// The edit policy refuses: under review, locked by another editor,
    /// an archived page stepped back to draft, or the revert would put
    /// the page live without the right to.
    Policy(PageEditRefusal),
}

/// What [`revert_page`] did.
pub(crate) struct Reverted {
    pub page: Page,
    pub sequence: i32,
    /// `false` for a revision saved before revisions kept the content.
    pub content_restored: bool,
}

/// Replace page `id`'s fields, status and content (tags, categories, the
/// type's fields and body) with those of revision `rev_id`, then capture a
/// NEW revision recording the revert. What the page holds now is captured
/// first when no revision has it. Panels saved row by row and translations
/// are not part of a revision. Tree-shape
/// fields (slug, path, depth, parent, sort order, URL) stay as they are —
/// moving the page is a tree concern, not a content one. Runs the edit
/// policy a save runs when `actor` is given.
pub(crate) async fn revert_page(
    pool: &rustango::sql::Pool,
    tenant: &rustango::core::tenant::TenantSlug,
    invalidator: &std::sync::Arc<dyn crate::cache_invalidate::PageCacheInvalidator>,
    id: i64,
    rev_id: i64,
    actor: Option<&PageEditActor>,
) -> Result<Result<Reverted, RevertRefusal>, AdminError> {
    let mut page = Page::objects().where_(Page::id.eq(id)).first(pool).await?.ok_or(AdminError::NotFound(id))?;
    let rev = crate::revision::Revision::objects()
        .where_(crate::revision::Revision::id.eq(rev_id))
        .where_(crate::revision::Revision::page_id.eq(id))
        .first(pool)
        .await?
        .ok_or(AdminError::NotFound(rev_id))?;
    if let Some(actor) = actor {
        if let Some(refusal) = super::handlers::edit_policy_refusal(pool, id, actor).await? {
            return Ok(Err(RevertRefusal::Policy(refusal)));
        }
    }
    // Over the current row, so a revision from before a column was added
    // still decodes.
    let mut merged = serde_json::to_value(&page).unwrap_or_default();
    if let (Some(into), Some(from)) = (merged.as_object_mut(), rev.snapshot.as_object()) {
        into.extend(from.clone());
    }
    let snapshot: Page = match serde_json::from_value(merged) {
        Ok(p) => p,
        Err(e) => return Ok(Err(RevertRefusal::Snapshot(e.to_string()))),
    };

    let old_status = page.status.clone();
    page.title = snapshot.title;
    page.page_type_id = snapshot.page_type_id;
    page.status = snapshot.status;
    page.published_at = snapshot.published_at;
    page.go_live_at = snapshot.go_live_at;
    page.expire_at = snapshot.expire_at;
    page.seo_title = snapshot.seo_title;
    page.seo_description = snapshot.seo_description;
    page.robots_index = snapshot.robots_index;
    page.sitemap_priority = snapshot.sitemap_priority;
    page.show_in_menus = snapshot.show_in_menus;
    page.preview_path = snapshot.preview_path;
    page.template_override = snapshot.template_override;
    page.og_title = snapshot.og_title;
    page.og_description = snapshot.og_description;
    page.twitter_card = snapshot.twitter_card;
    // A theme or photo deleted since stays off.
    page.theme_id = match snapshot.theme_id {
        Some(t) => crate::theme::Theme::objects().where_(crate::theme::Theme::id.eq(t)).first(pool).await?.map(|_| t),
        None => None,
    };
    page.og_image_media_id = match snapshot.og_image_media_id {
        Some(m) => crate::media::Media::objects().where_(crate::media::Media::id.eq(m)).first(pool).await?.map(|_| m),
        None => None,
    };
    let now = chrono::Utc::now();
    let published = crate::page::PageStatus::Published.as_str();
    if page.status == published {
        // The revision's expiry may have passed since.
        page.drop_contradicting_dates(now);
        page.last_published_at = Some(now);
    }
    // #556 — an archived page isn't stepped back to a draft in place.
    if old_status == crate::page::PageStatus::Archived.as_str()
        && page.status == crate::page::PageStatus::Draft.as_str()
    {
        return Ok(Err(RevertRefusal::Policy(PageEditRefusal::ArchivedUnpublish)));
    }
    if let Some(actor) = actor {
        if let Some(refusal) = super::handlers::go_live_refusal(pool, &page, &old_status, actor).await? {
            return Ok(Err(RevertRefusal::Policy(refusal)));
        }
        // A save of this live page would wait for review; so does this.
        if !actor.is_superuser && old_status == published {
            if let Some(wf) = crate::workflow::review_workflow_for_type(pool, page.page_type_id)
                .await?
                .filter(|wf| wf.require_reapproval_on_edit)
            {
                return Ok(Err(RevertRefusal::Policy(PageEditRefusal::ReapprovalRequired { workflow: wf.name })));
            }
        }
    }

    let content = crate::revision::content_of(&rev.snapshot).filter(|_| page.alias_of.is_none());
    if content.is_some() {
        keep_current(pool, id, actor.map(|a| a.id)).await?;
    }
    // The content first: a value its type refuses leaves the page as it is.
    if let Some(form) = &content {
        restore_content(pool, &page, form).await?;
    }
    page.save(pool).await?;
    if let Some(form) = &content {
        super::handlers::reindex_from_form(pool, &tenant.slug, id, form).await;
    }
    crate::revision::capture(pool, &page, actor.map(|a| a.id))
        .await
        .log_warn("revision not captured; the history has a gap");
    crate::cache_invalidate::purge_everywhere(pool, invalidator.clone(), tenant.clone(), vec![page.url_path.clone()]).await;
    crate::task_queue::sync_page_search(&tenant.slug, &page).await;
    // #553 — as a save that unpublishes.
    if old_status == published && !page.is_public() {
        crate::redirect::disable_for_page(pool, id, &format!("Linked page “{}” was unpublished", page.title))
            .await
            .log_warn("redirects of the unpublished page not disabled");
    }
    // #192 — audit log the restore.
    crate::page_log::record_or_warn(
        pool,
        id,
        crate::page_log::ACTION_RESTORE,
        actor.map(|a| a.id),
        format!("Reverted to revision #{}.", rev.sequence),
        Some(serde_json::json!({ "revision_id": rev_id, "sequence": rev.sequence })),
    )
    .await;
    Ok(Ok(Reverted { page, sequence: rev.sequence, content_restored: content.is_some() }))
}

/// Capture page `id` as stored when its newest revision holds other
/// content, or none: the revert is about to overwrite it.
async fn keep_current(pool: &rustango::sql::Pool, id: i64, actor_id: Option<i64>) -> Result<(), AdminError> {
    use crate::revision::{capture, content_of, Revision};
    let stored = Page::objects().where_(Page::id.eq(id)).first(pool).await?.ok_or(AdminError::NotFound(id))?;
    let newest = Revision::objects()
        .where_(Revision::page_id.eq(id))
        .order_by(&[("sequence", true)])
        .first(pool)
        .await?;
    let current = crate::page_form::content(pool, &stored).await;
    if current.is_none() || newest.and_then(|r| content_of(&r.snapshot)) != current {
        capture(pool, &stored, actor_id).await?;
    }
    Ok(())
}

/// Write a revision's content back, as a save of the editor form does.
async fn restore_content(
    pool: &rustango::sql::Pool,
    page: &Page,
    form: &std::collections::HashMap<String, String>,
) -> Result<(), AdminError> {
    use crate::category::{assign, Category};
    use crate::page_type_model::PageType;
    let id = page.id.get().copied().unwrap_or_default();
    let page_type = PageType::objects().where_(PageType::id.eq(page.page_type_id)).first(pool).await?;
    super::handlers::save_type_content(pool, page_type.as_ref(), page.page_type_id, id, form).await?;
    let tags: Vec<String> =
        form.get("tags").into_iter().flat_map(|t| t.split(',')).filter(|t| !t.is_empty()).map(str::to_owned).collect();
    crate::page_tag::replace_tags(pool, id, &tags).await?;
    // Categories deleted since are left out.
    let wanted = assign::parse_id_list(form.get(assign::FORM_KEY).map_or("", String::as_str));
    let known: std::collections::HashSet<i64> = if wanted.is_empty() {
        Default::default()
    } else {
        let rows = Category::objects().where_(Category::id.is_in(wanted.iter().copied())).fetch(pool).await?;
        rows.iter().filter_map(|c| c.id.get().copied()).collect()
    };
    let ids: Vec<i64> = wanted.into_iter().filter(|c| known.contains(c)).collect();
    assign::save_from_form(pool, id, Some(&serde_json::json!(ids).to_string())).await?;
    Ok(())
}

// --------------------------------------------------------------- privacy

/// Who may view a page, as the privacy form posts it.
pub(crate) struct PrivacyInput<'a> {
    /// `none`, `login`, `groups`, `permission` or `password`.
    pub kind: &'a str,
    /// Cleartext, hashed and discarded; blank keeps the stored hash when
    /// the page already asks for a password.
    pub password: &'a str,
    /// Role ids, for `groups`.
    pub group_ids: Vec<i64>,
    /// Permission codenames, for `permission`.
    pub codenames: Vec<String>,
}

/// What [`set_privacy`] did.
pub(crate) enum PrivacyDone {
    /// The restriction was removed: the page is public.
    Removed,
    /// `none` asked for, and there was no restriction.
    NothingToRemove,
    /// The page is restricted to `kind` now.
    Set(RestrictionKind),
}

/// Why [`set_privacy`] refused.
pub(crate) enum PrivacyRefusal {
    UnknownKind(String),
    /// Switching to `password` from another kind needs a password.
    PasswordRequiredToSwitch,
    /// A new password restriction needs a password.
    PasswordRequired,
    /// The page is private already, and the actor may not publish it.
    PublishRequired,
}

/// Set or clear page `id`'s own view restriction. Anyone who may edit the
/// page can make a public one private; once it is private, by its own rule,
/// one above it or its type's, a change needs the publish right.
pub(crate) async fn set_privacy(
    pool: &rustango::sql::Pool,
    id: i64,
    input: PrivacyInput<'_>,
    actor: Option<(i64, bool)>,
) -> Result<Result<PrivacyDone, PrivacyRefusal>, AdminError> {
    use rustango::sql::Auto;
    let page = Page::objects().where_(Page::id.eq(id)).first(pool).await?.ok_or(AdminError::NotFound(id))?;
    let existing = crate::view_restriction::direct_for_page(pool, id).await?;
    if input.kind == "none" && existing.is_none() {
        return Ok(Ok(PrivacyDone::NothingToRemove));
    }
    let private = existing.is_some()
        || crate::view_restriction::effective_or_type_for_page(pool, &page).await?.is_some();
    if private && !may_open(pool, id, actor).await {
        return Ok(Err(PrivacyRefusal::PublishRequired));
    }
    if input.kind == "none" {
        return Ok(Ok(match existing {
            Some(row) => {
                row.delete(pool).await?;
                PrivacyDone::Removed
            }
            None => PrivacyDone::NothingToRemove,
        }));
    }
    let Some(kind) = RestrictionKind::parse(input.kind) else {
        return Ok(Err(PrivacyRefusal::UnknownKind(input.kind.to_owned())));
    };
    let password_hash = if matches!(kind, RestrictionKind::Password) {
        // Reuse the existing hash when the editor left the field blank on
        // a page that's already password-protected — lets them flip
        // groups/login back to password without remembering the original.
        if input.password.is_empty() {
            match &existing {
                Some(row) if row.kind == kind.as_str() => row.password_hash.clone(),
                Some(_) => return Ok(Err(PrivacyRefusal::PasswordRequiredToSwitch)),
                None => return Ok(Err(PrivacyRefusal::PasswordRequired)),
            }
        } else {
            crate::passwords::hash(input.password)
                .await
                .map_err(|e| AdminError::Validation(format!("password hash failed: {e}")))?
        }
    } else {
        String::new()
    };
    let group_ids = if matches!(kind, RestrictionKind::Groups) { input.group_ids } else { Vec::new() };
    let codenames = if matches!(kind, RestrictionKind::Permission) { input.codenames } else { Vec::new() };
    match existing {
        Some(mut row) => {
            row.kind = kind.as_str().to_owned();
            row.password_hash = password_hash;
            row.group_ids = serde_json::json!(group_ids);
            row.codenames = serde_json::json!(codenames);
            row.save(pool).await?;
        }
        None => {
            let mut row = PageViewRestriction {
                id: Auto::Unset,
                page_id: id,
                kind: kind.as_str().to_owned(),
                password_hash,
                group_ids: serde_json::json!(group_ids),
                codenames: serde_json::json!(codenames),
                created_at: Auto::Unset,
                updated_at: Auto::Unset,
            };
            row.insert(pool).await?;
        }
    }
    Ok(Ok(PrivacyDone::Set(kind)))
}

// --------------------------------------------------------------- preview

/// A signed link to a page's draft.
pub(crate) struct PreviewLink {
    pub token: String,
    /// UNIX seconds.
    pub expires_at: i64,
    /// The headless API path that serves the draft with the token.
    pub api_path: String,
    /// The decoupled frontend's preview URL, when the site (or the page)
    /// names one.
    pub frontend_url: Option<String>,
}

/// Mint a short-lived signed preview token for page `id`, so a decoupled
/// frontend (or anyone holding the link) can fetch its DRAFT.
pub(crate) async fn preview_link(
    pool: &rustango::sql::Pool,
    tenant: &rustango::core::tenant::TenantSlug,
    id: i64,
) -> Result<PreviewLink, AdminError> {
    let page = Page::objects().where_(Page::id.eq(id)).first(pool).await?.ok_or(AdminError::NotFound(id))?;
    let expires_at = chrono::Utc::now().timestamp() + PREVIEW_TOKEN_TTL_SECS;
    let token = crate::preview_token::mint(tenant, id, expires_at);
    let base = crate::preview_url::configured_base(pool).await?;
    let frontend_url = crate::preview_url::for_page(base.as_deref(), &page.preview_path, &token, id, &page.url_path);
    Ok(PreviewLink {
        api_path: format!("/api/v2/pages/{id}/?preview_token={token}"),
        token,
        expires_at,
        frontend_url,
    })
}
