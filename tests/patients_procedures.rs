use app::models::{Patient, Procedure, ProcedurePhoto, ProcedureReturn, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_procedure_is_deleted_with_its_photos_and_returns(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    create!(ProcedurePhoto::factory() { procedure: &procedure }).await?;
    create!(ProcedureReturn::factory() { procedure: &procedure }).await?;
    let kept = create!(Procedure::factory() { patient: &patient }).await?;

    app.delete(format!("/patients/{}/procedures/{}", patient.id, procedure.id))
        .acting_as(&user)
        .from(&format!("/patients/{}", patient.id))
        .await
        .assert_redirect_back_without_errors();

    assert!(Procedure::find(procedure.id).await?.is_none());
    assert!(Procedure::find(kept.id).await?.is_some());
    assert_eq!(ProcedurePhoto::query().count().await?, 0);
    assert_eq!(ProcedureReturn::query().count().await?, 0);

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
