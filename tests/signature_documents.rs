use app::http::handlers::signature_documents;
use app::models::{SignatureEvent, SignatureProvenance, SignerRole, SigningChannel};
use app::support::storage::DOCUMENTS;
use laravel::model::create;
use laravel::storage;
use laravel::str::Ulid;
use laravel::testing::prelude::*;
use sha2::{Digest, Sha256};

/// The key Laravel's own URL signing tests use, so the vector below can be
/// recomputed with `hash_hmac('sha256', $url, $key)` in PHP.
const KEY: &str = "base64:2fl+Ktvkfl+Fuz4Qp/A75G2RTiWVA/ZoKZvp6fiiM10=";

const PHP_ULID: &str = "01JFZ8Q4V6S3M2N1P0R9T7W5XY";

/// `URL::temporarySignedRoute('public.sign.download', 2000000000, [...])` as
/// the PHP app's signing page mints it.
const PHP_LINK: &str = "http://localhost/assinar/documentos/01JFZ8Q4V6S3M2N1P0R9T7W5XY/baixar\
                        ?expires=2000000000\
                        &signature=d14e486b9fe92bd9516571241bbc6af9295b472708dbfc9c9c6a51fdfca7ca69";

const PDF: &[u8] = b"%PDF-1.4 documento originalmente assinado";

fn download_app() -> Application {
    app::testing::configure()
        .with_envs([("APP_KEY", KEY), ("APP_URL", "http://localhost")])
        .create()
}

/// A patient's public-link signature whose archive still matches its hash.
async fn archived_event() -> laravel::Result<SignatureEvent> {
    archived_event_as(SignerRole::Patient, laravel::str::ulid()).await
}

async fn archived_event_as(role: SignerRole, ulid: Ulid) -> laravel::Result<SignatureEvent> {
    let path = format!("user_test/patients/test/agreements/{ulid}.pdf");
    let event = create!(SignatureEvent::factory().through_public_link() {
        ulid: ulid,
        signer_role: role,
        storage_path: path.as_str(),
        document_sha256: hex::encode(Sha256::digest(PDF)),
        document_byte_size: PDF.len() as i32,
    })
    .await?;

    storage::disk(DOCUMENTS)?.put(&path, PDF.to_vec()).await?;

    Ok(event)
}

fn link(ulid: impl ToString) -> laravel::Result<String> {
    laravel::url::temporary_signed_route(signature_documents::show, 15.minutes(), ulid.to_string())
}

#[laravel::test(app = download_app)]
async fn the_signer_downloads_the_exact_archived_pdf(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let event = archived_event().await?;

    let response = app.get(link(event.ulid)?).await;

    response
        .assert_ok()
        .assert_download("documento-assinado.pdf")
        .assert_header_contains("content-type", "application/pdf")
        .assert_header_contains("cache-control", "private")
        .assert_header_contains("cache-control", "no-store")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("referrer-policy", "no-referrer");

    assert_eq!(response.text().as_bytes(), PDF);

    Ok(())
}

#[laravel::test(app = download_app)]
async fn a_link_the_php_app_signed_downloads_the_document(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    archived_event_as(SignerRole::Patient, PHP_ULID.parse().expect("a valid ulid")).await?;

    app.get(PHP_LINK)
        .await
        .assert_ok()
        .assert_download("documento-assinado.pdf");

    Ok(())
}

#[laravel::test(app = download_app)]
async fn the_download_requires_a_valid_unexpired_signature(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let event = archived_event().await?;

    app.get(format!("/assinar/documentos/{}/baixar", event.ulid))
        .await
        .assert_forbidden();

    let expired = laravel::url::temporary_signed_route(
        signature_documents::show,
        laravel::now() - 1.minutes(),
        event.ulid.to_string(),
    )?;

    app.get(expired).await.assert_forbidden();

    app.get(PHP_LINK.replace("2000000000", "2000000001"))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = download_app)]
async fn ineligible_signature_evidence_is_not_found(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;

    let cases = [
        (
            SigningChannel::InClinic,
            SignerRole::Patient,
            SignatureProvenance::Live,
            Some("fingerprint"),
        ),
        (
            SigningChannel::PublicLink,
            SignerRole::Professional,
            SignatureProvenance::Live,
            Some("fingerprint"),
        ),
        (
            SigningChannel::PublicLink,
            SignerRole::Patient,
            SignatureProvenance::Backfilled,
            Some("fingerprint"),
        ),
        (
            SigningChannel::PublicLink,
            SignerRole::Patient,
            SignatureProvenance::Live,
            None,
        ),
    ];

    for (channel, role, provenance, fingerprint) in cases {
        let event = create!(SignatureEvent::factory() {
            signing_channel: channel,
            signer_role: role,
            provenance: provenance,
            link_fingerprint: fingerprint,
            document_sha256: hex::encode(Sha256::digest(PDF)),
            document_byte_size: PDF.len() as i32,
        })
        .await?;

        storage::disk(DOCUMENTS)?.put(&event.storage_path, PDF.to_vec()).await?;

        app.get(link(event.ulid)?).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test(app = download_app)]
async fn a_guardian_who_signed_for_the_patient_may_download(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let event = archived_event_as(SignerRole::LegalGuardian, laravel::str::ulid()).await?;

    app.get(link(event.ulid)?).await.assert_ok();

    Ok(())
}

#[laravel::test(app = download_app)]
async fn a_missing_archive_fails_closed(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let event = archived_event().await?;

    storage::disk(DOCUMENTS)?.delete(&event.storage_path).await?;

    app.get(link(event.ulid)?).await.assert_not_found();

    Ok(())
}

#[laravel::test(app = download_app)]
async fn a_changed_archive_fails_closed(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let event = archived_event().await?;

    storage::disk(DOCUMENTS)?
        .put(&event.storage_path, b"%PDF altered".to_vec())
        .await?;

    app.get(link(event.ulid)?).await.assert_not_found();

    Ok(())
}

#[laravel::test(app = download_app)]
async fn an_unknown_document_is_not_found(app: Application) -> laravel::Result<()> {
    app.get(link(PHP_ULID)?).await.assert_not_found();

    Ok(())
}

#[laravel::test(app = download_app)]
async fn the_download_is_rate_limited(app: Application) -> laravel::Result<()> {
    let url = link(PHP_ULID)?;

    for _ in 0..10 {
        app.get(&url).await.assert_not_found();
    }

    app.get(&url).await.assert_status(429);

    Ok(())
}
