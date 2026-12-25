//! Library, form and category operations shared by the admin screens and
//! the MCP tools (#984): revert a library item, save and publish a form,
//! read a form's submissions, create and update categories. Each returns
//! what the caller renders in its own shape; a refusal writes nothing.

use std::collections::{HashMap, HashSet};

use crate::log_err::LogErr as _;
use rustango::core::Column as _;
use rustango::sql::{CounterPool as _, FetcherPool as _, FetcherTx as _};

use super::AdminError;
use crate::category::model::{self as category_model, Category, CategoryError, NewCategory, Taxonomy};
use crate::forms::submit::FormEntry;
use crate::snippet::Snippet;

// ---------------------------------------------------------------- library

/// Whether a library item other than `snippet` has its slug. Deleted forms
/// count: their rows keep theirs.
pub(crate) async fn snippet_slug_taken(pool: &rustango::sql::Pool, snippet: &Snippet) -> Result<bool, AdminError> {
    let same = Snippet::objects()
        .with_trashed()
        .where_(Snippet::slug.eq(snippet.slug.clone()))
        .fetch(pool)
        .await?;
    Ok(same.iter().any(|s| s.id.get() != snippet.id.get()))
}

/// Delete a library item with what belongs to it: translations, revisions,
/// its links from pages, and its rows in the reference index.
pub(crate) async fn delete_snippet(pool: &rustango::sql::Pool, snippet: Snippet) -> Result<(), AdminError> {
    use crate::page_snippet_m2m::PageSnippetM2M;
    use crate::reference_index::{ReferenceIndex, KIND_SNIPPET};
    use crate::snippet::SnippetRevision;
    use crate::snippet_translation::SnippetTranslation;
    let id = snippet.id.get().copied().unwrap_or_default();
    rustango::atomic!(pool, |tx| {
        let mut guard = tx.lock().await?;
        let tx = &mut *guard;
        for row in SnippetTranslation::objects().where_(SnippetTranslation::snippet_id.eq(id)).fetch_tx(tx).await? {
            row.delete_tx(tx).await?;
        }
        for row in SnippetRevision::objects().where_(SnippetRevision::snippet_id.eq(id)).fetch_tx(tx).await? {
            row.delete_tx(tx).await?;
        }
        for row in PageSnippetM2M::objects().where_(PageSnippetM2M::snippet_id.eq(id)).fetch_tx(tx).await? {
            row.delete_tx(tx).await?;
        }
        let refs = ReferenceIndex::objects()
            .where_(ReferenceIndex::from_kind.eq(KIND_SNIPPET.to_owned()))
            .where_(ReferenceIndex::from_id.eq(id))
            .fetch_tx(tx)
            .await?;
        for row in refs {
            row.delete_tx(tx).await?;
        }
        snippet.delete_tx(tx).await?;
        Ok::<_, rustango::sql::ExecError>(())
    })
    .await?;
    Ok(())
}

/// Restore snippet `id` to its revision `sequence`, and capture the revert
/// as a fresh revision when the type keeps them, so the timeline stays
/// linear. `Ok(None)` when the snippet or the revision is missing.
pub(crate) async fn revert_snippet(
    pool: &rustango::sql::Pool,
    id: i64,
    sequence: i32,
    captured_by: Option<i64>,
) -> Result<Option<Snippet>, AdminError> {
    let Some(rev) = crate::snippet::revision_by_sequence(pool, id, sequence).await? else {
        return Ok(None);
    };
    let Some(mut snippet) = Snippet::objects().where_(Snippet::id.eq(id)).first(pool).await? else {
        return Ok(None);
    };
    // Re-hydrate from the snapshot — title / body / slug / data /
    // folder_path / type_name. Skip primary key + audit timestamps.
    let current_slug = snippet.slug.clone();
    let snap = &rev.snapshot;
    if let Some(v) = snap.get("title").and_then(|v| v.as_str()) {
        snippet.title = v.to_owned();
    }
    if let Some(v) = snap.get("slug").and_then(|v| v.as_str()) {
        snippet.slug = v.to_owned();
    }
    if let Some(v) = snap.get("body_markdown").and_then(|v| v.as_str()) {
        snippet.body_markdown = v.to_owned();
    }
    if let Some(v) = snap.get("folder_path").and_then(|v| v.as_str()) {
        snippet.folder_path = v.to_owned();
    }
    if let Some(v) = snap.get("type_name").and_then(|v| v.as_str()) {
        snippet.type_name = v.to_owned();
    }
    if let Some(v) = snap.get("data") {
        snippet.data = v.clone();
    }
    // Its old slug may belong to another item by now: keep the current one.
    if snippet_slug_taken(pool, &snippet).await? {
        snippet.slug = current_slug;
    }
    snippet.save(pool).await?;
    if crate::library::find_handler(&snippet.type_name).is_some_and(|h| h.revisions_enabled()) {
        crate::snippet::capture_revision(pool, &snippet, captured_by)
            .await
            .log_warn("revision not captured; the history has a gap");
    }
    Ok(Some(snippet))
}

// ------------------------------------------------------------------ forms

/// The form snippet `id`; `NotFound` for a missing row or another type.
pub(crate) async fn form_snippet(pool: &rustango::sql::Pool, id: i64) -> Result<Snippet, AdminError> {
    Snippet::objects()
        .where_(Snippet::id.eq(id))
        .where_(Snippet::type_name.eq("form".to_owned()))
        .first(pool)
        .await?
        .ok_or(AdminError::NotFound(id))
}

/// Save `form` as the draft of `snippet` (rich text sanitized; the live
/// form is untouched until published) and keep the form's email target
/// in step with its recipients. Returns the builder's warnings, a failed
/// notification sync among them.
pub(crate) async fn save_form_draft(
    pool: &rustango::sql::Pool,
    snippet: &mut Snippet,
    mut form: crate::forms::schema::Form,
) -> Result<Vec<String>, AdminError> {
    form.sanitize_rich_text();
    let mut warnings = crate::forms::schema::validate(&form);
    snippet.data = crate::forms::schema::save_draft_value(&snippet.data, &form);
    snippet.save(pool).await?;
    let id = snippet.id.get().copied().unwrap_or_default();
    if let Err(e) =
        crate::notify::targets::sync_form_email(pool, id, &snippet.title, &form.settings.notify_emails).await
    {
        tracing::warn!(
            target: "rustango_cms::notify",
            error = %e, form_id = id,
            "could not sync the form's email notification target"
        );
        warnings.push(format!("Email notifications are off: {e}."));
    }
    Ok(warnings)
}

/// Publish `form`: it becomes the live form and the draft, and a revision
/// is captured.
pub(crate) async fn publish_form(
    pool: &rustango::sql::Pool,
    snippet: &mut Snippet,
    mut form: crate::forms::schema::Form,
    captured_by: Option<i64>,
) -> Result<(), AdminError> {
    form.sanitize_rich_text();
    snippet.data = crate::forms::schema::publish_value(&form);
    snippet.save(pool).await?;
    if crate::library::find_handler(&snippet.type_name).is_some_and(|h| h.revisions_enabled()) {
        crate::snippet::capture_revision(pool, snippet, captured_by)
            .await
            .log_warn("revision not captured; the history has a gap");
    }
    Ok(())
}

/// The Forms screen's rows (per-form field count, submission count,
/// latest submission, action URLs), newest-edited first.
///
/// Deleted forms come last: their submissions stay readable.
pub(crate) async fn forms_list_rows(pool: &rustango::sql::Pool) -> Result<Vec<serde_json::Value>, AdminError> {
    let mut forms: Vec<Snippet> =
        Snippet::objects().with_trashed().where_(Snippet::type_name.eq("form".to_owned())).fetch(pool).await?;
    forms.sort_by_key(|f| (f.deleted_at.is_some(), std::cmp::Reverse(f.updated_at.get().copied())));

    // Per-form submission count + latest submission, grouped in Rust — the
    // tri-dialect pattern used by `counts_by_type` / the pages `child_counts`
    // (no SQL GROUP BY helper in the codebase).
    let entries: Vec<FormEntry> = FormEntry::objects().fetch(pool).await?;
    let mut counts: HashMap<i64, i64> = HashMap::new();
    let mut last_at: HashMap<i64, String> = HashMap::new();
    for e in &entries {
        *counts.entry(e.form_snippet_id).or_default() += 1;
        if let Some(at) = e.submitted_at.get() {
            let s = at.format("%Y-%m-%d %H:%M").to_string();
            let slot = last_at.entry(e.form_snippet_id).or_default();
            if s > *slot {
                *slot = s;
            }
        }
    }

    Ok(forms
        .iter()
        .map(|s| {
            let id = s.id.get().copied().unwrap_or_default();
            let parsed = crate::forms::schema::parse(&s.data).unwrap_or_default();
            serde_json::json!({
                "id": id,
                "title": s.title,
                "slug": s.own_slug(),
                "deleted": s.deleted_at.is_some(),
                "deleted_at": s.deleted_at.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default(),
                "fields": parsed.field_count(),
                "submissions": counts.get(&id).copied().unwrap_or(0),
                "last_submission": last_at.get(&id).cloned().unwrap_or_default(),
                "unpublished_changes": crate::forms::schema::has_unpublished_changes(&s.data),
                "updated_at": s.updated_at.get().map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default(),
                "build_url": format!("/cms-admin/forms/{id}/build"),
                "submissions_url": format!("/cms-admin/forms/{id}/submissions"),
                "delete_url": format!("/cms-admin/library/{id}/delete"),
                "restore_url": format!("/cms-admin/forms/{id}/restore"),
            })
        })
        .collect())
}

/// One form's submissions with what showing them needs.
pub(crate) struct FormSubmissions {
    pub form: Snippet,
    /// `(field key, column label)` of every answer-collecting field, then
    /// of the questions since removed that `entries` answer.
    pub columns: Vec<(String, String)>,
    /// Keys of the file-upload fields, whose answers are storage keys.
    pub file_keys: HashSet<String>,
    /// Newest first.
    pub entries: Vec<FormEntry>,
    /// Source page id → its URL path, for provenance.
    pub page_urls: HashMap<i64, String>,
}

fn submissions_of(form_id: i64) -> rustango::query::QuerySet<FormEntry> {
    FormEntry::objects()
        .where_(FormEntry::form_snippet_id.eq(form_id))
        // `id` breaks timestamp ties, so pages never repeat or skip rows.
        .order_by(&[("submitted_at", true), ("id", true)])
}

/// How many submissions form `form_id` holds.
pub(crate) async fn count_submissions(pool: &rustango::sql::Pool, form_id: i64) -> Result<usize, AdminError> {
    let n = submissions_of(form_id).count(pool).await?;
    Ok(usize::try_from(n).unwrap_or_default())
}

/// Form `form_id`'s submissions, newest first: all of them, or the
/// `(limit, offset)` slice. `NotFound` unless it is a form, deleted or not.
pub(crate) async fn form_submissions(
    pool: &rustango::sql::Pool,
    form_id: i64,
    slice: Option<(i64, i64)>,
) -> Result<FormSubmissions, AdminError> {
    let form = Snippet::objects()
        .with_trashed()
        .where_(Snippet::id.eq(form_id))
        .where_(Snippet::type_name.eq("form".to_owned()))
        .first(pool)
        .await?
        .ok_or(AdminError::NotFound(form_id))?;
    let parsed = crate::forms::schema::parse(&form.data).unwrap_or_default();
    let mut columns: Vec<(String, String)> = parsed
        .fields()
        .filter(|f| f.field_type.collects_value() && !f.key.is_empty())
        .map(|f| (f.key.clone(), if f.label.is_empty() { f.key.clone() } else { f.label.clone() }))
        .collect();
    let file_keys: HashSet<String> = parsed
        .fields()
        .filter(|f| matches!(f.field_type, crate::forms::schema::FieldType::File))
        .map(|f| f.key.clone())
        .collect();
    let entries: Vec<FormEntry> = match slice {
        Some((limit, offset)) => submissions_of(form_id).limit(limit).offset(offset).fetch(pool).await?,
        None => submissions_of(form_id).fetch(pool).await?,
    };
    // An answer outlives its question: a removed or renamed one keeps a
    // column under its key.
    let removed: std::collections::BTreeSet<&String> = entries
        .iter()
        .filter_map(|e| e.data_json.as_object())
        .flat_map(|answers| answers.keys())
        .filter(|k| !columns.iter().any(|(key, _)| key == *k))
        .collect();
    columns.extend(removed.into_iter().map(|k| (k.clone(), k.clone())).collect::<Vec<_>>());
    // Only the pages the submissions came from, not the whole tree; in
    // chunks, so a CSV export over many source pages stays under every
    // backend's bind-parameter limit.
    let mut page_urls = HashMap::new();
    let ids: Vec<i64> = entries
        .iter()
        .map(|e| e.source_page_id)
        .filter(|i| *i != 0)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    for chunk in ids.chunks(500) {
        match crate::page::Page::objects().where_(crate::page::Page::id.is_in(chunk.to_vec())).fetch(pool).await {
            Ok(pages) => {
                for p in pages {
                    if let Some(pid) = p.id.get().copied() {
                        page_urls.insert(pid, p.url_path.clone());
                    }
                }
            }
            Err(e) => tracing::warn!(target: "rustango_cms::admin", error = %e, "source-page lookup failed"),
        }
    }
    Ok(FormSubmissions { form, columns, file_keys, entries, page_urls })
}

/// One submission answer as text: a multi-value answer joined with `; `.
pub(crate) fn submission_cell(data: &serde_json::Value, key: &str) -> String {
    match data.get(key) {
        Some(serde_json::Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect::<Vec<_>>()
            .join("; "),
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

/// An uploaded file's name (the storage key minus its unique prefix) and
/// the admin link that downloads it.
pub(crate) fn submission_file(form_id: i64, key: &str) -> (String, String) {
    let name = key.split_once('-').map_or(key, |(_, n)| n).to_owned();
    (name, format!("/cms-admin/forms/{form_id}/submissions/file/{key}"))
}

// ------------------------------------------------------------- categories

/// The vocabulary `slug`; an unknown one is a validation error.
pub(crate) async fn taxonomy(pool: &rustango::sql::Pool, slug: &str) -> Result<Taxonomy, AdminError> {
    crate::category::find_taxonomy(pool, slug)
        .await
        .map_err(|e| AdminError::Validation(e.to_string()))?
        .ok_or_else(|| AdminError::Validation(format!("unknown taxonomy `{slug}`")))
}

/// Why a category save was refused.
pub(crate) enum CategoryRefusal {
    NameRequired,
    /// The model's own refusal (duplicate slug, depth, cycle, …).
    Invalid(CategoryError),
}

/// Create a category in `tax`.
pub(crate) async fn create_category(
    pool: &rustango::sql::Pool,
    tax: &Taxonomy,
    new: NewCategory,
) -> Result<Category, CategoryRefusal> {
    if new.name.trim().is_empty() {
        return Err(CategoryRefusal::NameRequired);
    }
    category_model::create(pool, tax.id.get().copied().unwrap_or_default(), new)
        .await
        .map_err(CategoryRefusal::Invalid)
}

/// Save category `id`'s fields, move it under `new.parent_id`, and save
/// the vocabulary's extension fields from `ext` when given.
pub(crate) async fn update_category(
    pool: &rustango::sql::Pool,
    tax: &Taxonomy,
    id: i64,
    new: NewCategory,
    ext: Option<&HashMap<String, String>>,
) -> Result<Category, CategoryRefusal> {
    if new.name.trim().is_empty() {
        return Err(CategoryRefusal::NameRequired);
    }
    let tid = tax.id.get().copied().unwrap_or_default();
    category_model::update_and_move(pool, tid, id, new).await.map_err(CategoryRefusal::Invalid)?;
    if let (Some(form), Some(handler)) = (ext, crate::category::find_handler(&tax.slug)) {
        if let Err(e) = handler.save_ext(pool, id, form).await {
            tracing::warn!(category_id = id, error = %e, "category extension save failed");
        }
    }
    Category::objects()
        .where_(Category::id.eq(id))
        .first(pool)
        .await
        .map_err(|e| CategoryRefusal::Invalid(e.into()))?
        .ok_or(CategoryRefusal::Invalid(CategoryError::NotFound(id)))
}
