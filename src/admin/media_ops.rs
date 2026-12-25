//! Media library changes shared by the admin's media screens and the MCP
//! tools (#983): edit an item's text and focal point, replace its file
//! in place, delete it, report unused items, create or edit a
//! collection. A refusal is returned for the caller to render in its own
//! shape; nothing is written when refused.

use rustango::core::Column as _;
use rustango::sql::FetcherPool as _;

use super::AdminError;
use crate::log_err::LogErr as _;
use crate::media::{Media, MediaCollection};
use crate::rendition::MediaRendition;

/// Delete cached renditions: their stored files (best effort), then the
/// rows, so the next request regenerates them.
pub(crate) async fn purge_renditions(
    pool: &rustango::sql::Pool,
    org_slug: &str,
    renditions: Vec<MediaRendition>,
) -> Result<(), AdminError> {
    for r in renditions {
        crate::media_storage::disk_for(org_slug)
            .delete(&crate::media_storage::key(org_slug, &r.storage_key))
            .await
            .log_warn("stored file not deleted; the blob is orphaned");
        r.delete(pool).await?;
    }
    Ok(())
}

/// Remove a stored file (best effort) unless an item still uses it: the
/// key is content hash plus name, so equal uploads share one file.
pub(crate) async fn release_file(pool: &rustango::sql::Pool, org_slug: &str, storage_key: &str) {
    use rustango::sql::CounterPool as _;
    match Media::objects().where_(Media::storage_key.eq(storage_key.to_owned())).count(pool).await {
        Ok(0) => crate::media_storage::disk_for(org_slug)
            .delete(&crate::media_storage::key(org_slug, storage_key))
            .await
            .log_warn("stored file not deleted; the blob is orphaned"),
        Ok(_) => {}
        Err(e) => tracing::warn!(target: "rustango_cms::admin", error = %e, "file use not checked; the blob is kept"),
    }
}

/// Delete a media item: the rows in one step (its renditions reference
/// it, so they go first), then the stored files. A foreign key of the
/// host's own that still points at the item refuses the delete, and
/// nothing is lost.
pub(crate) async fn delete_media(pool: &rustango::sql::Pool, org_slug: &str, row: Media) -> Result<(), AdminError> {
    let id = row.id.get().copied().unwrap_or_default();
    let of_item = || MediaRendition::objects().where_(MediaRendition::media_id.eq(id));
    let renditions = of_item().fetch(pool).await?;
    let drop_renditions = of_item().compile_delete().map_err(rustango::sql::ExecError::from)?;
    let (storage_key, filename) = (row.storage_key.clone(), row.filename.clone());
    let deleted = rustango::atomic!(pool, |tx| {
        let mut guard = tx.lock().await?;
        let tx = &mut *guard;
        rustango::sql::delete_tx(&drop_renditions, tx).await?;
        release_foreign_keys(tx, id).await?;
        row.delete_tx(tx).await?;
        Ok::<_, rustango::sql::ExecError>(())
    })
    .await;
    if let Err(e) = deleted {
        use crate::media_usage::Use;
        let holder = crate::media_usage::uses_of(pool, id).await?.into_iter().find_map(|u| match u {
            Use::Page { title, .. } => Some(title),
            _ => None,
        });
        return Err(match holder {
            Some(title) => {
                AdminError::Validation(format!("{filename} is still used on “{title}”. Take it off that page first."))
            }
            None => e.into(),
        });
    }
    for r in renditions {
        crate::media_storage::disk_for(org_slug)
            .delete(&crate::media_storage::key(org_slug, &r.storage_key))
            .await
            .log_warn("stored file not deleted; the blob is orphaned");
    }
    release_file(pool, org_slug, &storage_key).await;
    Ok(())
}

/// Clear the columns with a foreign key to the item (a page's share
/// image, a category's images), which would otherwise block deleting an
/// item still in use. References inside JSON content just go stale.
async fn release_foreign_keys(
    tx: &mut rustango::sql::PoolTx<'_>,
    id: i64,
) -> Result<(), rustango::sql::ExecError> {
    use crate::category::Category;
    use crate::page::Page;
    use rustango::core::SqlValue;

    Page::objects()
        .where_(Page::og_image_media_id.eq(Some(id)))
        .update()
        .set("og_image_media_id", SqlValue::Null)
        .execute_on(&mut *tx)
        .await?;
    Category::objects()
        .where_(Category::featured_image_id.eq(Some(id)))
        .update()
        .set("featured_image_id", SqlValue::Null)
        .execute_on(&mut *tx)
        .await?;
    Category::objects()
        .where_(Category::thumbnail_id.eq(Some(id)))
        .update()
        .set("thumbnail_id", SqlValue::Null)
        .execute_on(&mut *tx)
        .await?;
    Ok(())
}

/// An item's editable details, as the image editor posts them. The
/// focal point is a `0..1` fraction per axis; `None` clears it.
pub(crate) struct MediaEdit {
    pub title: String,
    pub alt_text: String,
    pub description: String,
    pub focal_point_x: Option<f32>,
    pub focal_point_y: Option<f32>,
    pub collection_id: Option<i64>,
}

/// Save `edit` onto `media`. A moved focal point purges the item's
/// renditions so they regenerate around the new centre; the result says
/// whether it moved.
pub(crate) async fn update_media(
    pool: &rustango::sql::Pool,
    org_slug: &str,
    media: &mut Media,
    edit: MediaEdit,
) -> Result<bool, AdminError> {
    media.title = edit.title.trim().to_owned();
    media.alt_text = edit.alt_text.trim().to_owned();
    media.description = edit.description.trim().to_owned();
    let clamp = |f: Option<f32>| f.map(|f| f.clamp(0.0, 1.0));
    let (new_x, new_y) = (clamp(edit.focal_point_x), clamp(edit.focal_point_y));
    let focal_changed = media.focal_point_x != new_x || media.focal_point_y != new_y;
    media.focal_point_x = new_x;
    media.focal_point_y = new_y;
    media.collection_id = edit.collection_id;
    media.save(pool).await?;
    if focal_changed {
        let renditions = MediaRendition::objects()
            .where_(MediaRendition::content_hash.eq(media.content_hash.clone()))
            .fetch(pool)
            .await?;
        purge_renditions(pool, org_slug, renditions).await?;
    }
    Ok(focal_changed)
}

/// Why a replacement file was not accepted — the admin's own error for it.
pub(crate) struct ReplaceRefusal(pub AdminError);

/// Swap `media`'s file for `bytes`, keeping its id (so every page using it
/// follows), title, alt text and focal point. The new file must be the
/// same kind (image stays image). The old stored file is removed when the
/// name changed, and the old content's renditions are purged.
pub(crate) async fn replace_media(
    pool: &rustango::sql::Pool,
    org_slug: &str,
    mut media: Media,
    raw_filename: &str,
    bytes: Vec<u8>,
) -> Result<Result<Media, ReplaceRefusal>, AdminError> {
    use sha2::{Digest, Sha256};

    let filename = super::handlers::sanitize_filename(raw_filename);
    if filename.is_empty() || bytes.is_empty() {
        return Ok(Err(ReplaceRefusal(AdminError::Upload("no file submitted".into()))));
    }
    let new_mime = mime_guess::from_path(&filename)
        .first_or_octet_stream()
        .essence_str()
        .to_owned();
    if let Err(e) = super::handlers::refuse_active_upload(&new_mime) {
        return Ok(Err(ReplaceRefusal(e)));
    }
    // Replacing an image with a non-image (or vice versa) would
    // silently break every consumer that branches on `kind`.
    let new_kind = Media::classify_mime(&new_mime).to_owned();
    if new_kind != media.kind {
        return Ok(Err(ReplaceRefusal(AdminError::Validation(format!(
            "Replacement kind `{new_kind}` does not match existing `{}` — replace must keep the media type.",
            media.kind
        )))));
    }

    // EXIF strip + decode for dimensions, same as the upload path.
    let (bytes, decoded_dims) = crate::rendition::strip_exif_off_runtime(bytes, new_mime.clone()).await;

    let digest = Sha256::digest(&bytes);
    let new_hash = digest.iter().fold(String::with_capacity(64), |mut acc, b| {
        use std::fmt::Write as _;
        let _ = write!(acc, "{b:02x}");
        acc
    });

    let new_storage_key = format!("{}-{}", &new_hash[..16.min(new_hash.len())], filename);
    crate::media_storage::disk_for(org_slug)
        .save(&crate::media_storage::key(org_slug, &new_storage_key), &bytes)
        .await
        .map_err(|e| AdminError::Upload(format!("write: {e}")))?;

    let old_storage_key = media.storage_key.clone();
    let old_hash = media.content_hash.clone();
    let (new_w, new_h): (Option<i32>, Option<i32>) = decoded_dims
        .map(|(w, h)| (Some(w as i32), Some(h as i32)))
        .unwrap_or((None, None));

    media.filename = filename;
    media.storage_key = new_storage_key;
    media.content_hash = new_hash;
    media.mime = new_mime;
    media.size = bytes.len() as i64;
    media.width = new_w;
    media.height = new_h;
    media.save(pool).await?;

    // Content-addressed naming: an identical replacement reuses the path.
    if old_storage_key != media.storage_key {
        release_file(pool, org_slug, &old_storage_key).await;
    }
    if old_hash != media.content_hash {
        let stale = MediaRendition::objects()
            .where_(MediaRendition::content_hash.eq(old_hash))
            .fetch(pool)
            .await?;
        purge_renditions(pool, org_slug, stale).await?;
    }
    Ok(Ok(media))
}

/// The unused-media report.
pub(crate) struct UnusedMedia {
    /// Every item in the library.
    pub total: usize,
    /// Items in use somewhere.
    pub used: usize,
    /// Items nothing uses, newest first.
    pub unused: Vec<Media>,
}

/// Items no page (code extensions and page-builder data, blocks
/// included), library element or site setting uses.
pub(crate) async fn unused_media(pool: &rustango::sql::Pool) -> Result<UnusedMedia, AdminError> {
    let all: Vec<Media> = Media::objects().order_by(&[("uploaded_at", true)]).fetch(pool).await?;
    let used = crate::media_usage::used(pool).await?;
    let total = all.len();
    let unused = all
        .into_iter()
        .filter(|m| m.id.get().copied().is_some_and(|id| !used.contains(&id)))
        .collect();
    Ok(UnusedMedia { total, used: used.len(), unused })
}

/// A collection's settings, as the collection form posts them.
pub(crate) struct CollectionInput<'a> {
    pub name: &'a str,
    /// `None` puts the collection at the top of the tree.
    pub parent_id: Option<i64>,
    /// `None` keeps the current order (100 for a new collection).
    pub sort_order: Option<i32>,
}

/// Create (`id: None`) or edit a collection. `Ok(Err)` is the admin's
/// validation message; a missing collection is `NotFound`.
pub(crate) async fn save_collection(
    pool: &rustango::sql::Pool,
    id: Option<i64>,
    input: &CollectionInput<'_>,
) -> Result<Result<MediaCollection, &'static str>, AdminError> {
    let existing = match id {
        Some(id) => Some(
            MediaCollection::objects()
                .where_(MediaCollection::id.eq(id))
                .first(pool)
                .await?
                .ok_or(AdminError::NotFound(id))?,
        ),
        None => None,
    };
    let name = input.name.trim().to_owned();
    if name.is_empty() {
        return Ok(Err("Collection name is required."));
    }
    let Some(mut row) = existing else {
        let mut row = MediaCollection {
            id: rustango::sql::Auto::Unset,
            name,
            parent_id: input.parent_id,
            sort_order: input.sort_order.unwrap_or(100),
            created_at: rustango::sql::Auto::Unset,
        };
        row.insert(pool).await?;
        return Ok(Ok(row));
    };
    // parent_id = self would orphan the row from the tree walk.
    if input.parent_id.is_some() && input.parent_id == row.id.get().copied() {
        return Ok(Err("A collection cannot be its own parent."));
    }
    if let (Some(id), Some(parent)) = (row.id.get().copied(), input.parent_id) {
        if is_within(pool, id, parent).await? {
            return Ok(Err("A collection cannot move under one of its own sub-collections."));
        }
    }
    row.name = name;
    row.parent_id = input.parent_id;
    if let Some(so) = input.sort_order {
        row.sort_order = so;
    }
    row.save(pool).await?;
    Ok(Ok(row))
}

/// Is `candidate` inside `collection`'s subtree (or the collection
/// itself)? A parent from there would cut the subtree off the tree.
pub(crate) async fn is_within(
    pool: &rustango::sql::Pool,
    collection: i64,
    candidate: i64,
) -> Result<bool, AdminError> {
    let mut current = Some(candidate);
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = current {
        if id == collection {
            return Ok(true);
        }
        if !seen.insert(id) {
            return Ok(false);
        }
        current = MediaCollection::objects()
            .where_(MediaCollection::id.eq(id))
            .first(pool)
            .await?
            .and_then(|c| c.parent_id);
    }
    Ok(false)
}
