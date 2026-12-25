//! Changes to a live page held for review.
//!
//! When a page type's review workflow has *Re-approval on edit* on, a
//! non-superuser's save of a live page doesn't touch the page: the posted
//! form is kept here, the live page stays as it is, and the review
//! starts. The editor shows the pending version (to the author and the
//! reviewer); the final approval applies it through the normal save path,
//! and cancelling the review discards it. One row per page — a later save
//! replaces it. Translations of the page are held the same way, next to
//! the form and per locale.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use rustango::sql::Auto;
use rustango::Model;
use serde::{Deserialize, Serialize};

/// Where [`PendingChange::form`] keeps translations: `{locale id: {field
/// path: text}}`. An empty text removes the live translation.
const TRANSLATIONS_KEY: &str = "__translations";

/// Held translations, by locale id and field path.
pub(crate) type HeldTranslations = BTreeMap<i64, BTreeMap<String, String>>;

#[derive(Model, Debug, Clone, Serialize, Deserialize)]
#[rustango(table = "cms_page_pending_change", app = "cms")]
pub struct PendingChange {
    #[rustango(primary_key)]
    pub id: Auto<i64>,

    #[rustango(fk = "cms_page", on = "id", unique)]
    pub page_id: i64,

    /// The posted editor form (field name → value), exactly as the save
    /// path takes it, plus held translations. Read it with
    /// [`Self::form_map`].
    pub form: serde_json::Value,

    /// Who proposed it.
    pub created_by: Option<i64>,

    #[rustango(auto_now)]
    pub updated_at: Auto<DateTime<Utc>>,
}

impl PendingChange {
    /// The form as the save path takes it.
    #[must_use]
    pub fn form_map(&self) -> HashMap<String, String> {
        self.form
            .as_object()
            .map(|m| {
                m.iter()
                    .filter(|(k, _)| *k != TRANSLATIONS_KEY)
                    .map(|(k, v)| (k.clone(), v.as_str().map_or_else(|| v.to_string(), str::to_owned)))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Whether the page's own form is held, not only translations.
    pub(crate) fn has_form(&self) -> bool {
        self.form.as_object().is_some_and(|m| m.keys().any(|k| k != TRANSLATIONS_KEY))
    }

    pub(crate) fn translations(&self) -> HeldTranslations {
        self.form
            .get(TRANSLATIONS_KEY)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default()
    }
}

fn to_value(form: &HashMap<String, String>, translations: &HeldTranslations) -> serde_json::Value {
    let mut map: serde_json::Map<String, serde_json::Value> = form
        .iter()
        .filter(|(k, _)| *k != TRANSLATIONS_KEY)
        .map(|(k, v)| (k.clone(), v.clone().into()))
        .collect();
    if !translations.is_empty() {
        map.insert(TRANSLATIONS_KEY.to_owned(), serde_json::json!(translations));
    }
    map.into()
}

/// The page's held change, if any.
///
/// # Errors
/// Driver / query failures.
pub async fn for_page(
    pool: &rustango::sql::Pool,
    page_id: i64,
) -> Result<Option<PendingChange>, rustango::sql::ExecError> {
    use rustango::core::Column as _;
    PendingChange::objects()
        .where_(PendingChange::page_id.eq(page_id))
        .first(pool)
        .await
}

/// Keep `form` as the page's held change, replacing an earlier one. Held
/// translations stay.
///
/// # Errors
/// Driver / query failures.
pub async fn hold(
    pool: &rustango::sql::Pool,
    page_id: i64,
    form: &HashMap<String, String>,
    by: Option<i64>,
) -> Result<(), rustango::sql::ExecError> {
    let row = for_page(pool, page_id).await?;
    let translations = row.as_ref().map(PendingChange::translations).unwrap_or_default();
    store(pool, page_id, row, form, &translations, by).await
}

/// Keep `fields` as the page's held translations for one locale, replacing
/// earlier ones; none drops them. The held form and other locales stay.
///
/// # Errors
/// Driver / query failures.
pub(crate) async fn hold_translations(
    pool: &rustango::sql::Pool,
    page_id: i64,
    locale_id: i64,
    fields: BTreeMap<String, String>,
    by: Option<i64>,
) -> Result<(), rustango::sql::ExecError> {
    let row = for_page(pool, page_id).await?;
    let mut translations = row.as_ref().map(PendingChange::translations).unwrap_or_default();
    if fields.is_empty() {
        translations.remove(&locale_id);
    } else {
        translations.insert(locale_id, fields);
    }
    let form = row.as_ref().map(PendingChange::form_map).unwrap_or_default();
    store(pool, page_id, row, &form, &translations, by).await
}

/// Write the held change; nothing held means no row.
async fn store(
    pool: &rustango::sql::Pool,
    page_id: i64,
    row: Option<PendingChange>,
    form: &HashMap<String, String>,
    translations: &HeldTranslations,
    by: Option<i64>,
) -> Result<(), rustango::sql::ExecError> {
    if form.is_empty() && translations.is_empty() {
        if let Some(row) = row {
            row.delete(pool).await?;
        }
        return Ok(());
    }
    let value = to_value(form, translations);
    match row {
        Some(mut row) => {
            row.form = value;
            row.created_by = by;
            row.save(pool).await?;
        }
        None => {
            let mut row = PendingChange {
                id: Auto::Unset,
                page_id,
                form: value,
                created_by: by,
                updated_at: Auto::Unset,
            };
            row.save(pool).await?;
        }
    }
    Ok(())
}

/// Drop the held form (a direct save supersedes it, or it was applied).
/// Held translations stay.
///
/// # Errors
/// Driver / query failures.
pub(crate) async fn discard_form(pool: &rustango::sql::Pool, page_id: i64) -> Result<(), rustango::sql::ExecError> {
    let Some(row) = for_page(pool, page_id).await?.filter(PendingChange::has_form) else {
        return Ok(());
    };
    let (translations, by) = (row.translations(), row.created_by);
    store(pool, page_id, Some(row), &HashMap::new(), &translations, by).await
}

/// Drop the page's held change (applied, discarded, or the page deleted).
///
/// # Errors
/// Driver / query failures.
pub async fn discard(pool: &rustango::sql::Pool, page_id: i64) -> Result<(), rustango::sql::ExecError> {
    if let Some(row) = for_page(pool, page_id).await? {
        row.delete(pool).await?;
    }
    Ok(())
}
