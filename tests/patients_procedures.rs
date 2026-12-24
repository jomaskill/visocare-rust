use app::models::{Patient, Procedure, ProcedurePhoto, ProcedureReturn, User};
use app::support::storage::PHOTOS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

/// A photo of the procedure, with its file.
async fn photographed(procedure: &Procedure, path: &str) -> laravel::Result<ProcedurePhoto> {
    storage::disk(PHOTOS)?.put(path, b"foto".to_vec()).await?;

    create!(ProcedurePhoto::factory() { procedure: procedure, storage_path: path }).await
}

#[laravel::test]
async fn a_procedure_is_deleted_with_its_photos_and_returns(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    let before = photographed(&procedure, "user_ana/patients/maria/procedures/antes.jpg").await?;
    let after = photographed(&procedure, "user_ana/patients/maria/procedures/depois.jpg").await?;
    create!(ProcedureReturn::factory() { procedure: &procedure }).await?;
    let kept = create!(Procedure::factory() { patient: &patient }).await?;
    let kept_photo = photographed(&kept, "user_ana/patients/maria/procedures/retorno.jpg").await?;
    let someone_elses = Procedure::factory().create().await?;
    let someone_elses_photo = photographed(&someone_elses, "user_ana/patients/joana/procedures/antes.jpg").await?;

    app.delete(format!("/patients/{}/procedures/{}", patient.id, procedure.id))
        .acting_as(&user)
        .from(&format!("/patients/{}", patient.id))
        .await
        .assert_redirect_back_without_errors();

    assert!(Procedure::find(procedure.id).await?.is_none());
    assert!(Procedure::find(kept.id).await?.is_some());
    assert_eq!(ProcedureReturn::query().count().await?, 0);

    for photo in [&before, &after] {
        app.assert_model_missing(photo).await;
        disk.assert_missing(&photo.storage_path).await;
    }

    for photo in [&kept_photo, &someone_elses_photo] {
        app.assert_model_exists(photo).await;
        disk.assert_exists(&photo.storage_path).await;
    }

    Ok(())
}

#[laravel::test]
async fn a_procedure_stays_while_a_photo_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    // Every disk refuses a path that climbs out of its root.
    let photo = create!(ProcedurePhoto::factory() { procedure: &procedure, storage_path: "../fora.jpg" }).await?;

    app.delete(format!("/patients/{}/procedures/{}", patient.id, procedure.id))
        .acting_as(&user)
        .from(&format!("/patients/{}", patient.id))
        .await
        .assert_redirect_back_without_errors();

    app.assert_model_exists(&procedure).await;
    app.assert_model_exists(&photo).await;

    Ok(())
}

#[laravel::test]
async fn only_the_patients_own_procedures_can_be_deleted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let someone_elses = Procedure::factory().create().await?;

    app.delete(format!("/patients/{}/procedures/{}", patient.id, someone_elses.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    let archived = create!(Patient::factory().archived() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &archived }).await?;

    app.delete(format!("/patients/{}/procedures/{}", archived.id, procedure.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    let intruder = User::factory().create().await?;
    let mine = create!(Procedure::factory() { patient: &patient }).await?;

    app.delete(format!("/patients/{}/procedures/{}", patient.id, mine.id))
        .acting_as(&intruder)
        .await
        .assert_not_found();

    assert_eq!(Procedure::query().count().await?, 3);

    Ok(())
}
