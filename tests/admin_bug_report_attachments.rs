use app::models::{BugReport, User};
use app::support::storage::DOCUMENTS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

const PATH: &str = "user_1/bug-reports/relato.jpg";

fn attachment_of(report: &BugReport) -> String {
    format!("/admin/reports/{}/attachment", report.id)
}

async fn report_with_attachment(bytes: &[u8]) -> laravel::Result<BugReport> {
    storage::disk(DOCUMENTS)?.put(PATH, bytes.to_vec()).await?;

    create!(BugReport::factory() {
        attachment_disk: DOCUMENTS,
        attachment_path: PATH,
        attachment_byte_size: i64::try_from(bytes.len()).unwrap(),
    })
    .await
}

#[laravel::test]
async fn an_admin_streams_the_exact_stored_bytes_with_private_headers(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(DOCUMENTS)?;
    let admin = User::factory().admin().create().await?;
    let report = report_with_attachment(b"conteudo-jpeg-falso").await?;

    let response = app.get(attachment_of(&report)).acting_as(&admin).await;

    response
        .assert_ok()
        .assert_download(&format!("relato-{}.jpg", report.id))
        .assert_header("content-type", "image/jpeg")
        .assert_header("content-length", "19")
        .assert_header("cache-control", "private, no-store, max-age=0")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("referrer-policy", "no-referrer");

    assert_eq!(response.text(), "conteudo-jpeg-falso");

    Ok(())
}

#[laravel::test]
async fn a_professional_is_forbidden(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let report = report_with_attachment(b"conteudo-jpeg-falso").await?;

    app.get(attachment_of(&report))
        .acting_as(&user)
        .await
        .assert_status(403);

    Ok(())
}

#[laravel::test]
async fn a_guest_is_sent_to_login(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(DOCUMENTS)?;
    let report = report_with_attachment(b"conteudo-jpeg-falso").await?;

    app.get(attachment_of(&report)).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn a_report_whose_object_is_missing_is_not_found(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(DOCUMENTS)?;
    let admin = User::factory().admin().create().await?;
    let report = create!(BugReport::factory() {
        attachment_disk: DOCUMENTS,
        attachment_path: "ausente.jpg",
        attachment_byte_size: 10,
    })
    .await?;

    app.get(attachment_of(&report))
        .acting_as(&admin)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_report_without_an_attachment_is_not_found(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(DOCUMENTS)?;
    let admin = User::factory().admin().create().await?;
    let report = BugReport::factory().create().await?;

    app.get(attachment_of(&report))
        .acting_as(&admin)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_size_mismatch_is_not_found(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(DOCUMENTS)?;
    let admin = User::factory().admin().create().await?;

    storage::disk(DOCUMENTS)?.put(PATH, b"curto".to_vec()).await?;

    let report = create!(BugReport::factory() {
        attachment_disk: DOCUMENTS,
        attachment_path: PATH,
        attachment_byte_size: 999,
    })
    .await?;

    app.get(attachment_of(&report))
        .acting_as(&admin)
        .await
        .assert_not_found();

    Ok(())
}
