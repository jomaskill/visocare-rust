use app::models::{Patient, PhotoLabel, Procedure, ProcedurePhoto, User};
use app::support::storage::PHOTOS;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

fn procedures_of(patient: &Patient) -> String {
    format!("/patients/{}/procedures", patient.id)
}

#[laravel::test]
async fn a_new_procedure_keeps_the_photos_taken_with_it(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(procedures_of(&patient))
        .acting_as(&user)
        .form([
            ("category", "lips_filling"),
            ("procedure_date", "2026-04-14"),
            ("labels[]", "antes"),
            ("labels[]", "depois"),
        ])
        .attach("photos[]", Attachment::fake_image("antes.png", 640, 480))
        .attach("photos[]", Attachment::fake_image("depois.png", 640, 480))
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let procedure = Procedure::query()
        .filter(Procedure::patient_id.eq(patient.id))
        .first()
        .await?
        .expect("the procedure was recorded");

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
        assert!(photo.storage_path.contains(&format!("_Proc_{}/", procedure.id)));
    }

    Ok(())
}

#[laravel::test]
async fn only_images_are_accepted_and_nothing_is_recorded_otherwise(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(procedures_of(&patient))
        .acting_as(&user)
        .form([("category", "lips_filling"), ("procedure_date", "2026-04-14")])
        .attach("photos[]", Attachment::fake("ficha.pdf", 12))
        .await
        .assert_invalid(&["photos"]);

    assert_eq!(
        Procedure::query()
            .filter(Procedure::patient_id.eq(patient.id))
            .count()
            .await?,
        0
    );

    Ok(())
}
