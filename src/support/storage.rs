//! Where uploaded photos and archived documents live, laid out as the
//! PHP app's `StorageService` lays them out, since both apps share the buckets:
//! `user_{slug}/patients/{slug}/...`. Only procedure photo names differ, by a
//! suffix that keeps them unique.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use laravel::prelude::*;
use laravel::storage;
use laravel::str;
use laravel::time::Timestamp;

use crate::models::{Patient, PhotoLabel, User};

/// Procedure photos.
pub const PHOTOS: &str = "r2";

/// Signed documents only. Never given a public URL.
pub const DOCUMENTS: &str = "r2-docs";

/// Treatment plan backgrounds under this folder were saved on the PHP server's
/// own disk before the bucket existed, so this app can neither show nor delete
/// them.
pub const LEGACY_BACKGROUND_FOLDER: &str = "treatment-plans/";

const MAX_WIDTH: u32 = 1600;
const JPEG_QUALITY: u8 = 85;

/// How long a link to a photo keeps working once the page hands it out.
const PHOTO_LINK_LIFETIME_MINUTES: i64 = 60;

/// A photo in the bucket, in the shape `procedure_photos` stores it.
#[derive(Debug, PartialEq)]
pub struct StoredPhoto {
    pub storage_path: String,
    pub storage_url: String,
}

/// A signed document in the private bucket. There is deliberately no URL:
/// these files are streamed through an authenticated route.
#[derive(Debug, PartialEq)]
pub struct ArchivedDocument {
    pub storage_disk: &'static str,
    pub storage_path: String,
    pub byte_size: usize,
}

/// Resizes a procedure photo to at most 1600 px wide, re-encodes it as JPEG
/// and stores it under the procedure's folder for its label.
pub async fn upload_photo(
    image: &[u8],
    user: &User,
    patient: &Patient,
    procedure_id: i64,
    label: PhotoLabel,
    now: Timestamp,
) -> laravel::Result<StoredPhoto> {
    // Decoding a phone photo takes long enough to stall other requests.
    let image = image.to_vec();
    let content = tokio::task::spawn_blocking(move || resize_to_jpeg(&image)).await??;
    let path = photo_path(user, patient, procedure_id, label, now);
    let disk = storage::disk(PHOTOS)?;

    disk.put(&path, content).await?;

    Ok(StoredPhoto {
        storage_url: disk.url(&path).await?,
        storage_path: path,
    })
}

/// Shrinks the patient photo a treatment plan is marked on and stores it
/// under the patient's `treatment-plans/backgrounds` folder.
pub async fn upload_treatment_plan_background(
    image: &[u8],
    user: &User,
    patient: &Patient,
) -> laravel::Result<StoredPhoto> {
    let image = image.to_vec();
    let content = tokio::task::spawn_blocking(move || resize_to_jpeg(&image)).await??;
    let path = format!(
        "{}/treatment-plans/backgrounds/bg_{}.jpg",
        patient_root(user, patient),
        str::uuid()
    );
    let disk = storage::disk(PHOTOS)?;

    disk.put(&path, content).await?;

    Ok(StoredPhoto {
        storage_url: disk.url(&path).await?,
        storage_path: path,
    })
}

/// A short-lived link to a stored photo, so a copied URL stops working.
pub async fn photo_link(path: &str) -> laravel::Result<String> {
    storage::disk(PHOTOS)?
        .temporary_url(path, PHOTO_LINK_LIFETIME_MINUTES.minutes())
        .await
}

pub async fn delete_photo(path: &str) -> laravel::Result<()> {
    storage::disk(PHOTOS)?.delete(path).await
}

/// Archives a signed PDF in the private bucket, under the patient's
/// `subfolder` (`agreements` unless the document says otherwise).
pub async fn archive_document(
    content: &[u8],
    user: &User,
    patient: &Patient,
    subfolder: &str,
    filename: &str,
) -> laravel::Result<ArchivedDocument> {
    let path = format!("{}/{subfolder}/{filename}", patient_root(user, patient));

    storage::disk(DOCUMENTS)?.put(&path, content.to_vec()).await?;

    Ok(ArchivedDocument {
        storage_disk: DOCUMENTS,
        storage_path: path,
        byte_size: content.len(),
    })
}

/// Shrinks a bug report screenshot to a JPEG and archives it in the private
/// bucket, under the reporter's `bug-reports` folder.
pub async fn archive_bug_report_attachment(
    image: &[u8],
    user: &User,
    filename: &str,
) -> laravel::Result<ArchivedDocument> {
    let image = image.to_vec();
    let content = tokio::task::spawn_blocking(move || resize_to_jpeg(&image)).await??;
    let path = format!("{}/bug-reports/{filename}", user_root(user));
    let byte_size = content.len();

    storage::disk(DOCUMENTS)?.put(&path, content).await?;

    Ok(ArchivedDocument {
        storage_disk: DOCUMENTS,
        storage_path: path,
        byte_size,
    })
}

/// Removes an archived file from the disk its row names.
pub async fn delete_document(disk: &str, path: &str) -> laravel::Result<()> {
    storage::disk(disk)?.delete(path).await
}

/// The PHP app's path plus a random suffix: its timestamp alone repeats for
/// photos of one batch, and the later upload would overwrite the earlier.
fn photo_path(user: &User, patient: &Patient, procedure_id: i64, label: PhotoLabel, now: Timestamp) -> String {
    format!(
        "{}/procedures/{}_Proc_{procedure_id}/{}_{}_{}.jpg",
        patient_root(user, patient),
        folder_name(label),
        label.value(),
        now.strftime("%Y%m%d_%H%M%S"),
        str::random(8),
    )
}

fn patient_root(user: &User, patient: &Patient) -> String {
    let patient_segment = segment(patient.slug.as_deref()).unwrap_or_else(|| format!("patient_{}", patient.id));

    format!("{}/patients/{patient_segment}", user_root(user))
}

fn user_root(user: &User) -> String {
    let user_segment = segment(user.slug.as_deref()).unwrap_or_else(|| user.id.to_string());

    format!("user_{user_segment}")
}

fn segment(slug: Option<&str>) -> Option<String> {
    slug.filter(|slug| !slug.trim().is_empty()).map(str::to_owned)
}

/// The PHP enum's case names, which name the photo folders already in the
/// bucket.
fn folder_name(label: PhotoLabel) -> &'static str {
    match label {
        PhotoLabel::Before => "Before",
        PhotoLabel::After => "After",
        PhotoLabel::Marking => "Marking",
        PhotoLabel::FollowUp15Days => "Followup15D",
    }
}

fn resize_to_jpeg(bytes: &[u8]) -> laravel::Result<Vec<u8>> {
    let image = image::load_from_memory(bytes)?;

    let image = if image.width() > MAX_WIDTH {
        image.resize(MAX_WIDTH, u32::MAX, FilterType::Lanczos3)
    } else {
        image
    };

    let mut jpeg = Cursor::new(Vec::new());

    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY).encode_image(&image.to_rgb8())?;

    Ok(jpeg.into_inner())
}
