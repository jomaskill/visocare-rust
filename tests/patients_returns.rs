use app::models::{Patient, Procedure, ProcedureReturn, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

fn returns_of(procedure: &Procedure) -> String {
    format!("/patients/{}/procedures/{}/returns", procedure.patient_id, procedure.id)
}

#[laravel::test]
async fn the_patient_page_lists_each_procedures_returns_soonest_first(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    create!(ProcedureReturn::factory() { procedure: &procedure, return_date: civil::date(2026, 6, 2) }).await?;
    create!(ProcedureReturn::factory() {
        procedure: &procedure,
        return_date: civil::date(2026, 5, 10),
        notes: "Aplicou mais 4U",
    })
    .await?;
    ProcedureReturn::factory().create().await?;

    app.get(format!("/patients/{}", patient.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("procedures.0.returns", 2)
        .equals("procedures.0.returns.0.date", "10 de mai de 2026")
        .equals("procedures.0.returns.0.returnDate", "2026-05-10")
        .equals("procedures.0.returns.0.notes", "Aplicou mais 4U")
        .equals("procedures.0.returns.1.date", "02 de jun de 2026");

    Ok(())
}

#[laravel::test]
async fn a_return_can_be_logged(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;

    app.post(returns_of(&procedure))
        .acting_as(&user)
        .from(&format!("/patients/{}", patient.id))
        .form([("return_date", "2026-05-15"), ("notes", "Revisão concluída")])
        .await
        .assert_redirect_back_without_errors();

    app.post(returns_of(&procedure))
        .acting_as(&user)
        .form([("return_date", "2026-05-20"), ("notes", "")])
        .await
        .assert_redirect();

    let returns = procedure.returns().order_by(ProcedureReturn::return_date).get().await?;

    assert_eq!(returns.len(), 2);
    assert_eq!(returns[0].return_date, civil::date(2026, 5, 15));
    assert_eq!(returns[0].notes.as_deref(), Some("Revisão concluída"));
    assert_eq!(returns[1].notes, None);

    Ok(())
}

#[laravel::test]
async fn a_return_needs_a_date(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;

    app.post(returns_of(&procedure))
        .acting_as(&user)
        .form([("return_date", ""), ("notes", "Sem data")])
        .await
        .assert_invalid(&["return_date"]);

    assert_eq!(procedure.returns().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_return_can_be_edited_and_removed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    let visit = create!(ProcedureReturn::factory() {
        procedure: &procedure,
        return_date: civil::date(2026, 5, 10),
        notes: "Observação original",
    })
    .await?;

    app.put(format!("{}/{}", returns_of(&procedure), visit.id))
        .acting_as(&user)
        .from(&format!("/patients/{}", patient.id))
        .form([("return_date", "2026-05-12"), ("notes", "Observação atualizada")])
        .await
        .assert_redirect_back_without_errors();

    let edited = ProcedureReturn::find_or_fail(visit.id).await?;

    assert_eq!(edited.return_date, civil::date(2026, 5, 12));
    assert_eq!(edited.notes.as_deref(), Some("Observação atualizada"));

    app.delete(format!("{}/{}", returns_of(&procedure), visit.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    assert_eq!(procedure.returns().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn returns_of_other_procedures_are_out_of_reach(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    let someone_elses = ProcedureReturn::factory().create().await?;
    let theirs = Procedure::find_or_fail(someone_elses.procedure_id).await?;

    app.put(format!("{}/{}", returns_of(&procedure), someone_elses.id))
        .acting_as(&user)
        .form([("return_date", "2026-05-12")])
        .await
        .assert_not_found();

    app.delete(format!("{}/{}", returns_of(&procedure), someone_elses.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    app.post(returns_of(&theirs))
        .acting_as(&user)
        .form([("return_date", "2026-05-12")])
        .await
        .assert_not_found();

    assert_eq!(ProcedureReturn::query().count().await?, 1);

    Ok(())
}
