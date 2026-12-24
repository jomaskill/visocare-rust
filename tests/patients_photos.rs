use app::models::{Patient, PhotoLabel, Procedure, ProcedurePhoto, User};
use app::support::storage::PHOTOS;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

fn photos_of(procedure: &Procedure) -> String {
    format!("/patients/{}/procedures/{}/photos", procedure.patient_id, procedure.id)
}

#[laravel::test]
async fn photos_are_stored_with_their_labels(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;

    app.post(photos_of(&procedure))
        .acting_as(&user)
        .from(&format!("/patients/{}", patient.id))
        .form([("labels[]", "antes"), ("labels[]", "depois")])
        .attach("photos[]", Attachment::fake_image("frente.png", 640, 480))
        .attach("photos[]", Attachment::fake_image("perfil.png", 640, 480))
        .await
        .assert_redirect_back_without_errors();

    let photos = ProcedurePhoto::query()
        .filter(ProcedurePhoto::procedure_id.eq(procedure.id))
        .order_by(ProcedurePhoto::id)
        .get()
        .await?;

    assert_eq!(
        photos.iter().map(|photo| photo.label).collect::<Vec<_>>(),
        [PhotoLabel::Before, PhotoLabel::After],
    );

    for photo in &photos {
        disk.assert_exists(&photo.storage_path).await;
        assert!(photo.storage_path.ends_with(".jpg"));
    }

    Ok(())
}

#[laravel::test]
async fn photos_with_the_same_label_in_the_same_second_are_all_kept(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;

    app.freeze_second();

    app.post(photos_of(&procedure))
        .acting_as(&user)
        .form([("labels[]", "antes"), ("labels[]", "antes")])
        .attach("photos[]", Attachment::fake_image("frente.png", 640, 480))
        .attach("photos[]", Attachment::fake_image("perfil.png", 320, 240))
        .await
        .assert_redirect();

    let photos = ProcedurePhoto::query()
        .filter(ProcedurePhoto::procedure_id.eq(procedure.id))
        .order_by(ProcedurePhoto::id)
        .get()
        .await?;

    let mut sizes = Vec::new();

    for photo in &photos {
        let jpeg = storage::disk(PHOTOS)?.get(&photo.storage_path).await?;
        let saved = image::load_from_memory(&jpeg).expect("an image");

        sizes.push((saved.width(), saved.height()));
    }

    assert_eq!(sizes, [(640, 480), (320, 240)]);
    assert_ne!(photos[0].storage_path, photos[1].storage_path);

    Ok(())
}

#[laravel::test]
async fn a_photo_without_a_label_counts_as_before(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;

    app.post(photos_of(&procedure))
        .acting_as(&user)
        .attach("photos[]", Attachment::fake_image("frente.png", 320, 240))
        .await
        .assert_redirect();

    let photo = ProcedurePhoto::query()
        .filter(ProcedurePhoto::procedure_id.eq(procedure.id))
        .first()
        .await?
        .expect("the photo was stored");

    assert_eq!(photo.label, PhotoLabel::Before);

    Ok(())
}

#[laravel::test]
async fn only_images_are_accepted(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;

    app.post(photos_of(&procedure))
        .acting_as(&user)
        .attach("photos[]", Attachment::fake("laudo.pdf", 10))
        .await
        .assert_invalid(&["photos"]);

    app.post(photos_of(&procedure))
        .acting_as(&user)
        .form([("labels[]", "antes")])
        .await
        .assert_invalid(&["photos"]);

    app.post(photos_of(&procedure))
        .acting_as(&user)
        .form([("labels[]", "lateral")])
        .attach("photos[]", Attachment::fake_image("frente.png", 320, 240))
        .await
        .assert_invalid(&["labels.0"]);

    assert_eq!(ProcedurePhoto::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn photos_only_go_to_the_professionals_active_patients(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let someone_elses = Procedure::factory().create().await?;

    app.post(format!(
        "/patients/{}/procedures/{}/photos",
        patient.id, someone_elses.id
    ))
    .acting_as(&user)
    .attach("photos[]", Attachment::fake_image("frente.png", 320, 240))
    .await
    .assert_not_found();

    let archived = create!(Patient::factory().archived() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &archived }).await?;

    app.post(photos_of(&procedure))
        .acting_as(&user)
        .attach("photos[]", Attachment::fake_image("frente.png", 320, 240))
        .await
        .assert_not_found();

    assert_eq!(ProcedurePhoto::query().count().await?, 0);

    Ok(())
}
