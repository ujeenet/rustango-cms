//! Redirect changes shared by the admin's Redirects screen and the MCP
//! tools (#982): create or edit a rule, re-enable one, delete one. Each
//! returns a refusal the caller renders in its own shape; nothing is
//! written when refused.

use rustango::core::Column as _;

use super::AdminError;
use crate::page::Page;
use crate::redirect::Redirect;

/// A rule as the redirect form posts it. A picked page wins over the
/// typed path on its side.
pub(crate) struct RedirectInput {
    pub from_path: String,
    pub to_path: String,
    pub from_page_id: Option<i64>,
    pub to_page_id: Option<i64>,
    pub is_permanent: bool,
    pub overrides_live: bool,
    pub note: String,
}

/// Why a rule was not saved.
pub(crate) enum RedirectRefusal {
    /// A side is empty once the picked pages are resolved.
    MissingPath,
    /// More than one `*`, or a destination equal to its own from-path.
    Pattern(&'static str),
    /// `refuse_shadowed` was asked and a published page exists at the
    /// from-path, so the rule would never serve.
    ShadowedByLivePage,
    /// Another rule already starts at the from-path.
    Duplicate,
}

impl RedirectRefusal {
    /// The admin's flash text (an i18n key) for a form refusal; `None`
    /// for [`Self::ShadowedByLivePage`], which the admin never asks for.
    pub(crate) fn message(&self) -> Option<&'static str> {
        match self {
            Self::MissingPath => Some("From-path and to-path are both required."),
            Self::Pattern(msg) => Some(msg),
            Self::ShadowedByLivePage => None,
            Self::Duplicate => Some("Another redirect already starts at that from-path. Edit that one instead."),
        }
    }
}

/// How a saved rule competes with live pages.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shadow {
    /// Serves normally.
    None,
    /// A wildcard that overrides live pages: it can shadow many of them.
    WildcardOverride,
    /// An exact rule a published page hides until it goes.
    LivePage,
}

/// A saved rule and how it competes with live pages.
pub(crate) struct RedirectSaved {
    pub row: Redirect,
    pub shadow: Shadow,
}

/// Does `r` match the list search (lowercased `needle`)?
pub(crate) fn search_matches(r: &Redirect, needle: &str) -> bool {
    r.from_path.to_lowercase().contains(needle)
        || r.to_path.to_lowercase().contains(needle)
        || r.note.to_lowercase().contains(needle)
}

/// One rule by id; `NotFound` when missing.
pub(crate) async fn find(pool: &rustango::sql::Pool, id: i64) -> Result<Redirect, AdminError> {
    Redirect::objects()
        .where_(Redirect::id.eq(id))
        .first(pool)
        .await?
        .ok_or(AdminError::NotFound(id))
}

/// The from/to paths to store: a picked page snapshots its current
/// `url_path` (the serve path re-resolves a destination page live).
async fn effective_paths(
    pool: &rustango::sql::Pool,
    input: &RedirectInput,
) -> Result<(String, String), AdminError> {
    let mut from = input.from_path.trim().to_owned();
    let mut to = input.to_path.trim().to_owned();
    if let Some(pid) = input.from_page_id {
        if let Some(p) = Page::objects().where_(Page::id.eq(pid)).first(pool).await? {
            from = p.url_path;
        }
    }
    if let Some(pid) = input.to_page_id {
        if let Some(p) = Page::objects().where_(Page::id.eq(pid)).first(pool).await? {
            to = p.url_path;
        }
    }
    Ok((with_leading_slash(from), to))
}

/// Request paths start with a slash, so `old-news` would never match.
pub(crate) fn with_leading_slash(from: String) -> String {
    if from.is_empty() || from.starts_with(['/', '*']) || from.contains("://") {
        from
    } else {
        format!("/{from}")
    }
}

/// Reject a `from_path` with more than one `*` (a single glob is the
/// supported shape) and a rule whose destination matches its own
/// from-path.
pub(crate) fn pattern_error(from_path: &str, to_path: &str) -> Option<&'static str> {
    if from_path.matches('*').count() > 1 {
        Some("The from-path may contain at most one “*” wildcard (e.g. /old/* or */feed).")
    } else if crate::redirect::redirect_loops(from_path, to_path) {
        Some("That redirect points back at its own from-path, so visitors would loop.")
    } else {
        None
    }
}

/// How a rule from `from_path` competes with live pages. Wildcards are
/// meant to span subtrees, so only an exact non-override rule can be
/// hidden by a published page.
async fn shadow_of(
    pool: &rustango::sql::Pool,
    from_path: &str,
    overrides_live: bool,
) -> Shadow {
    let wildcard = crate::redirect::is_wildcard(from_path);
    if overrides_live && wildcard {
        return Shadow::WildcardOverride;
    }
    if overrides_live || wildcard {
        return Shadow::None;
    }
    match crate::resolver::resolve_path_in(pool, from_path).await {
        Ok(Some(_)) => Shadow::LivePage,
        _ => Shadow::None,
    }
}

/// Create (`id: None`) or edit a rule. An edit keeps the rule's enabled
/// state and hit count. With `refuse_shadowed`, an exact rule a published
/// page would hide is refused instead of saved with a warning.
pub(crate) async fn save_redirect(
    pool: &rustango::sql::Pool,
    id: Option<i64>,
    input: RedirectInput,
    refuse_shadowed: bool,
) -> Result<Result<RedirectSaved, RedirectRefusal>, AdminError> {
    let existing = match id {
        Some(id) => Some(find(pool, id).await?),
        None => None,
    };
    let (from, to) = effective_paths(pool, &input).await?;
    if from.is_empty() || to.is_empty() {
        return Ok(Err(RedirectRefusal::MissingPath));
    }
    if let Some(msg) = pattern_error(&from, &to) {
        return Ok(Err(RedirectRefusal::Pattern(msg)));
    }
    let same_from = Redirect::objects().where_(Redirect::from_path.eq(from.clone())).first(pool).await?;
    if same_from.is_some_and(|r| r.id.get().copied() != id) {
        return Ok(Err(RedirectRefusal::Duplicate));
    }
    let shadow = shadow_of(pool, &from, input.overrides_live).await;
    if refuse_shadowed && shadow == Shadow::LivePage {
        return Ok(Err(RedirectRefusal::ShadowedByLivePage));
    }
    let note = input.note.trim().to_owned();
    let row = match existing {
        Some(mut row) => {
            row.from_path = from;
            row.to_path = to;
            row.is_permanent = input.is_permanent;
            row.overrides_live = input.overrides_live;
            row.from_page_id = input.from_page_id;
            row.to_page_id = input.to_page_id;
            row.note = note;
            row.save(pool).await?;
            row
        }
        None => {
            use rustango::sql::Auto;
            let mut row = Redirect {
                id: Auto::Unset,
                from_path: from,
                to_path: to,
                is_permanent: input.is_permanent,
                note,
                hit_count: 0,
                overrides_live: input.overrides_live,
                from_page_id: input.from_page_id,
                to_page_id: input.to_page_id,
                is_active: true,
                disabled_reason: String::new(),
                last_hit_at: None,
                created_at: Auto::Unset,
                updated_at: Auto::Unset,
            };
            row.insert(pool).await?;
            row
        }
    };
    Ok(Ok(RedirectSaved { row, shadow }))
}

/// Turn a rule on (clearing why it was disabled) or off, with `reason`
/// shown in the list.
pub(crate) async fn set_enabled(
    pool: &rustango::sql::Pool,
    id: i64,
    enabled: bool,
    reason: &str,
) -> Result<Redirect, AdminError> {
    let mut row = find(pool, id).await?;
    row.is_active = enabled;
    row.disabled_reason = if enabled { String::new() } else { reason.chars().take(255).collect() };
    row.save(pool).await?;
    Ok(row)
}

/// Delete a rule; returns its `from → to` label.
pub(crate) async fn delete_redirect(pool: &rustango::sql::Pool, id: i64) -> Result<String, AdminError> {
    let row = find(pool, id).await?;
    let label = format!("{} → {}", row.from_path, row.to_path);
    row.delete(pool).await?;
    Ok(label)
}
