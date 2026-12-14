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
    /// Under itself or a descendant, or a placement rule refuses.
    Tree(TreeError),
    /// The page's type names the parents it may live under, so it can't
    /// be a root.
    NotAtRoot { type_name: String, parents: Vec<String> },
}

/// What [`move_page`] did.
pub(crate) struct Moved {
    pub page: Page,
    pub old_url_path: String,
}

/// Move page `id` and its subtree under `new_parent` (`None`: to the
/// root), with the placement rules a new page gets. Purges the old and
/// new URLs of the page and every descendant, and logs the move.
pub(crate) async fn move_page(
    pool: &rustango::sql::Pool,
    tenant: &rustango::tenancy::TenantSlug,
    invalidator: &std::sync::Arc<dyn crate::cache_invalidate::PageCacheInvalidator>,
    id: i64,
    new_parent: Option<i64>,
    actor_id: Option<i64>,
) -> Result<Result<Moved, MoveRefusal>, AdminError> {
    let mut page = Page::objects().where_(Page::id.eq(id)).first(pool).await?.ok_or(AdminError::NotFound(id))?;
    let parent = match new_parent {
        Some(pid) => match Page::objects().where_(Page::id.eq(pid)).first(pool).await? {
            Some(p) => Some(p),
            None => return Ok(Err(MoveRefusal::ParentMissing(pid))),
        },
        None => {
            // #614 — the rule a new root page gets.
            let pt = crate::page_type_model::PageType::objects()
                .where_(crate::page_type_model::PageType::id.eq(page.page_type_id))
                .first(pool)
                .await?;
            if let Some(pt) = pt {
                let parents = pt.allowed_parents();
                if !parents.is_empty() {
                    return Ok(Err(MoveRefusal::NotAtRoot { type_name: pt.type_name, parents }));
                }
            }
            None
        }
    };
    let old_url_path = page.url_path.clone();
    let old_descendant_urls: Vec<String> =
        page.descendants(pool).await?.into_iter().map(|d| d.url_path).collect();
    // One transaction moves the tree and its URLs together (#706).
    match page.move_to_pool(pool, parent.as_ref()).await {
        Ok(()) => {}
        Err(e @ (TreeError::CycleAttempt
        | TreeError::DisallowedChildType { .. }
        | TreeError::DisallowedParentType { .. })) => return Ok(Err(MoveRefusal::Tree(e))),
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
    rustango::__private_runtime::tokio::spawn(async move {
        crate::task_queue::purge_urls(purge_invalidator, purge_tenant, urls).await;
    });

    // #192 — audit-log the move.
    crate::page_log::record_or_warn(
        pool,
        id,
        crate::page_log::ACTION_MOVE,
        actor_id,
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
    tenant: &rustango::tenancy::TenantSlug,
    invalidator: &std::sync::Arc<dyn crate::cache_invalidate::PageCacheInvalidator>,
    id: i64,
    actor: Option<&PageEditActor>,
) -> Result<Cloned, AdminError> {
    let source = Page::objects().where_(Page::id.eq(id)).first(pool).await?.ok_or(AdminError::NotFound(id))?;

    let title = format!("{} (copy)", source.title);
    let base_slug = source.slug.trim_matches('-').to_owned();
    let slug = unique_sibling_slug(pool, source.parent_id, &format!("{base_slug}-copy")).await?;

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
}

/// Replace page `id`'s content fields and status with those of revision
/// `rev_id`, then capture a NEW revision recording the revert. Tree-shape
/// fields (slug, path, depth, parent, sort order, URL) stay as they are —
/// moving the page is a tree concern, not a content one. Runs the edit
/// policy a save runs when `actor` is given.
pub(crate) async fn revert_page(
    pool: &rustango::sql::Pool,
    tenant: &rustango::tenancy::TenantSlug,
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
    let snapshot: Page = match serde_json::from_value(rev.snapshot.clone()) {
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
    }

    page.save(pool).await?;
    crate::revision::capture(pool, &page, actor.map(|a| a.id))
        .await
        .log_warn("revision not captured; the history has a gap");
    crate::task_queue::purge_urls(invalidator.clone(), tenant.clone(), vec![page.url_path.clone()]).await;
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
    Ok(Ok(Reverted { page, sequence: rev.sequence }))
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
}

/// Set or clear page `id`'s own view restriction.
pub(crate) async fn set_privacy(
    pool: &rustango::sql::Pool,
    id: i64,
    input: PrivacyInput<'_>,
) -> Result<Result<PrivacyDone, PrivacyRefusal>, AdminError> {
    use rustango::sql::Auto;
    if Page::objects().where_(Page::id.eq(id)).first(pool).await?.is_none() {
        return Err(AdminError::NotFound(id));
    }
    let existing = crate::view_restriction::direct_for_page(pool, id).await?;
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
    tenant: &rustango::tenancy::TenantSlug,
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
