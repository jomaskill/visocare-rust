use app::models::{BugReport, User};
use app::support::storage::DOCUMENTS;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

async fn stored_files(user: &User) -> laravel::Result<Vec<String>> {
    storage::disk(DOCUMENTS)?
        .all_files(&format!("user_{}", user.slug.as_deref().unwrap_or_default()))
        .try_collect()
        .await
}

#[laravel::test]
async fn a_report_with_a_screenshot_archives_a_resized_jpeg_privately(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(DOCUMENTS)?;
    let user = create!(User::factory() { slug: "dra-ana" }).await?;

    app.post("/bug-reports")
        .acting_as(&user)
        .from("/patients/42")
        .form([
            ("description", "A tela de paciente travou ao salvar."),
            ("page", "/patients/42?aba=fotos"),
        ])
        .attach("photo", Attachment::fake_image("captura.png", 2400, 1200))
        .await
        .assert_redirect_back_without_errors();

    let report = BugReport::query().first().await?.expect("the report was saved");
    let path = report.attachment_path.clone().expect("an attachment path");

    assert_eq!(report.user_id, user.id);
    assert_eq!(report.description, "A tela de paciente travou ao salvar.");
    assert_eq!(report.attachment_disk.as_deref(), Some("r2-docs"));
    assert_eq!(report.page_path.as_deref(), Some("patients/42"));
    assert_eq!(report.route_name, None);
    assert!(path.starts_with("user_dra-ana/bug-reports/relato_"));
    assert!(path.ends_with(".jpg"));

    disk.assert_exists(&path).await;

    let jpeg = storage::disk(DOCUMENTS)?.get(&path).await?;
    let saved = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg).expect("a jpeg");

    assert_eq!((saved.width(), saved.height()), (1600, 800));
    assert_eq!(report.attachment_byte_size, Some(i64::try_from(jpeg.len()).unwrap()));

    Ok(())
}

#[laravel::test]
async fn two_screenshots_never_share_a_file(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(DOCUMENTS)?;
    let user = create!(User::factory() { slug: "dra-ana" }).await?;

    for _ in 0..2 {
        app.post("/bug-reports")
            .acting_as(&user)
            .form([("description", "Mesmo segundo.")])
            .attach("photo", Attachment::fake_image("captura.png", 320, 240))
            .await
            .assert_redirect();
    }

    assert_eq!(stored_files(&user).await?.len(), 2);

    Ok(())
}

#[laravel::test]
async fn a_report_without_a_screenshot_leaves_the_attachment_empty(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(DOCUMENTS)?;
    let user = create!(User::factory() { slug: "dra-ana" }).await?;

    app.post("/bug-reports")
        .acting_as(&user)
        .from("/inicio")
        .form([
            ("description", "Apenas uma descrição, sem imagem."),
            ("page", "/inicio"),
        ])
        .await
        .assert_redirect_back_without_errors();

    let report = BugReport::query().first().await?.expect("the report was saved");

    assert_eq!(report.attachment_disk, None);
    assert_eq!(report.attachment_path, None);
    assert_eq!(report.attachment_byte_size, None);
    assert_eq!(report.page_path.as_deref(), Some("inicio"));
    assert!(stored_files(&user).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_report_needs_a_description_and_an_image(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(DOCUMENTS)?;
    let user = create!(User::factory() { slug: "dra-ana" }).await?;

    app.post("/bug-reports")
        .acting_as(&user)
        .from("/inicio")
        .form([("description", "")])
        .await
        .assert_redirect_back_with_errors(&["description"]);

    app.post("/bug-reports")
        .acting_as(&user)
        .form([("description", "Enviei um PDF por engano.")])
        .attach("photo", Attachment::fake("relato.pdf", 10))
        .await
        .assert_invalid(&["photo"]);

    app.post("/bug-reports")
        .acting_as(&user)
        .form([("description", "á".repeat(5001))])
        .await
        .assert_invalid(&["description"]);

    assert_eq!(BugReport::query().count().await?, 0);
    assert!(stored_files(&user).await?.is_empty());

    app.post("/bug-reports")
        .acting_as(&user)
        .form([("description", "á".repeat(5000))])
        .await
        .assert_valid(&["description"]);

    assert_eq!(BugReport::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn the_dialog_lists_the_reporters_ten_latest_reports(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(BugReport::factory() { description: "RELATO DE OUTRO" }).await?;

    for day in 1..=12 {
        create!(BugReport::factory() {
            user: &user,
            description: format!("MEU RELATO {day}"),
            created_at: at(&format!("2026-03-{day:02}T13:00:00Z")),
        })
        .await?;
    }

    app.get("/bug-reports")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_count(10)
        .assert_json_path("0.description", "MEU RELATO 12")
        .assert_json_path("0.createdAt", "12/03/2026 10:00")
        .assert_json_path("9.description", "MEU RELATO 3")
        .assert_json_missing(serde_json::json!({ "description": "RELATO DE OUTRO" }));

    Ok(())
}

#[laravel::test]
async fn a_reporter_deletes_their_report_and_its_screenshot(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let path = "user_1/bug-reports/relato.jpg";

    storage::disk(DOCUMENTS)?.put(path, b"bytes".to_vec()).await?;

    let report = create!(BugReport::factory() {
        user: &user,
        attachment_disk: DOCUMENTS,
        attachment_path: path,
        attachment_byte_size: 5,
    })
    .await?;

    app.delete(format!("/bug-reports/{}", report.id))
        .acting_as(&user)
        .from("/inicio")
        .await
        .assert_redirect_back();

    assert_eq!(BugReport::query().count().await?, 0);
    disk.assert_missing(path).await;

    Ok(())
}

#[laravel::test]
async fn a_professional_cannot_delete_someone_elses_report(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let report = BugReport::factory().create().await?;

    app.delete(format!("/bug-reports/{}", report.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    assert_eq!(BugReport::query().count().await?, 1);

    Ok(())
}
