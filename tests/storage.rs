use std::io::Cursor;

use app::models::{Patient, PhotoLabel, User};
use app::support::storage::{self, ArchivedDocument, DOCUMENTS, PHOTOS};
use image::{ImageFormat, RgbImage};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());

    RgbImage::new(width, height)
        .write_to(&mut bytes, ImageFormat::Png)
        .expect("an encodable image");

    bytes.into_inner()
}

/// Checks the path is `prefix`, a random suffix and the extension.
fn assert_photo_path(path: &str, prefix: &str) {
    let suffix = path
        .strip_prefix(prefix)
        .and_then(|rest| rest.strip_prefix('_'))
        .and_then(|rest| rest.strip_suffix(".jpg"))
        .unwrap_or_else(|| panic!("{path} should be {prefix}_<suffix>.jpg"));

    assert_eq!(suffix.len(), 8);
    assert!(suffix.chars().all(|character| character.is_ascii_alphanumeric()));
}

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

#[laravel::test]
async fn a_photo_is_shrunk_to_a_jpeg_in_the_php_folder_layout(_app: Application) -> laravel::Result<()> {
    let photos = laravel::storage::fake(PHOTOS)?;
    let user = create!(User::factory() { slug: "dra-ana" }).await?;
    let patient = create!(Patient::factory() { user: &user, slug: "jose-silva" }).await?;

    let stored = storage::upload_photo(
        &png(3200, 1600),
        &user,
        &patient,
        42,
        PhotoLabel::FollowUp15Days,
        at("2026-03-10T13:05:09Z"),
    )
    .await?;

    assert_photo_path(
        &stored.storage_path,
        "user_dra-ana/patients/jose-silva/procedures/Followup15D_Proc_42/retorno_15d_20260310_130509",
    );
    assert!(!stored.storage_url.is_empty());

    photos.assert_exists(&stored.storage_path).await;

    let jpeg = laravel::storage::disk(PHOTOS)?.get(&stored.storage_path).await?;
    let saved = image::load_from_memory_with_format(&jpeg, ImageFormat::Jpeg).expect("a jpeg");

    assert_eq!((saved.width(), saved.height()), (1600, 800));

    assert!(
        storage::photo_link(&stored.storage_path)
            .await?
            .contains("retorno_15d_20260310_130509_")
    );

    storage::delete_photo(&stored.storage_path).await?;

    photos.assert_missing(&stored.storage_path).await;

    Ok(())
}

#[laravel::test]
async fn small_photos_keep_their_size_and_missing_slugs_fall_back_to_ids(_app: Application) -> laravel::Result<()> {
    let _photos = laravel::storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, slug: None::<String> }).await?;

    let stored = storage::upload_photo(
        &png(800, 600),
        &user,
        &patient,
        7,
        PhotoLabel::Before,
        at("2026-01-02T03:04:05Z"),
    )
    .await?;

    assert_photo_path(
        &stored.storage_path,
        &format!(
            "user_{}/patients/patient_{}/procedures/Before_Proc_7/antes_20260102_030405",
            user.id, patient.id
        ),
    );

    let jpeg = laravel::storage::disk(PHOTOS)?.get(&stored.storage_path).await?;
    let saved = image::load_from_memory(&jpeg).expect("an image");

    assert_eq!((saved.width(), saved.height()), (800, 600));

    Ok(())
}

#[laravel::test]
async fn a_file_that_is_not_an_image_is_refused(_app: Application) -> laravel::Result<()> {
    let _photos = laravel::storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    let result = storage::upload_photo(
        b"not an image",
        &user,
        &patient,
        1,
        PhotoLabel::After,
        at("2026-01-02T03:04:05Z"),
    )
    .await;

    assert!(result.is_err());

    Ok(())
}

#[laravel::test]
async fn signed_documents_go_to_the_private_bucket_without_a_url(_app: Application) -> laravel::Result<()> {
    let documents = laravel::storage::fake(DOCUMENTS)?;
    let user = create!(User::factory() { slug: "dra-ana" }).await?;
    let patient = create!(Patient::factory() { user: &user, slug: "jose-silva" }).await?;

    let archived = storage::archive_document(b"%PDF-1.7", &user, &patient, "agreements", "termo_1.pdf").await?;

    assert_eq!(
        archived,
        ArchivedDocument {
            storage_disk: "r2-docs",
            storage_path: "user_dra-ana/patients/jose-silva/agreements/termo_1.pdf".into(),
            byte_size: 8,
        },
    );

    documents.assert_contents(&archived.storage_path, b"%PDF-1.7").await;

    Ok(())
}
