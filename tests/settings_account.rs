use app::models::{Appointment, Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureAgreement, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn signed(patient: &Patient, kind: PatientAgreementType, years_ago: i64) -> laravel::Result<PatientAgreement> {
    create!(PatientAgreement::factory() {
        patient: patient,
        kind: kind,
        signed_at: laravel::now().minus(years_ago.years()).timestamp(),
    })
    .await
}

#[laravel::test]
async fn an_account_with_nothing_to_keep_is_deleted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let appointment = create!(Appointment::factory() { user: &user, patient: &patient }).await?;
    PatientAgreement::factory()
        .for_(PatientAgreement::patient, &patient)
        .create()
        .await?;

    app.delete("/settings/account")
        .acting_as(&user)
        .form([("password", "password")])
        .await
        .assert_redirect_to("/")
        .assert_guest();

    app.assert_model_missing(&user).await;
    app.assert_model_missing(&appointment).await;

    let patient = Patient::find_or_fail(patient.id).await?;
    assert_eq!(patient.user_id, None);

    Ok(())
}

#[laravel::test]
async fn an_account_holding_retained_patient_records_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    signed(&patient, PatientAgreementType::ImageAuthorization, 0).await?;

    app.delete("/settings/account")
        .acting_as(&user)
        .form([("password", "password")])
        .await
        .assert_invalid(&["password"]);

    app.assert_model_exists(&user).await;

    Ok(())
}

#[laravel::test]
async fn a_signed_consent_term_keeps_the_account(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().archived() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    create!(ProcedureAgreement::factory() {
        procedure: &procedure,
        signed_at: laravel::now().minus(15.years()).timestamp(),
    })
    .await?;

    app.delete("/settings/account")
        .acting_as(&user)
        .form([("password", "password")])
        .await
        .assert_invalid(&["password"]);

    app.assert_model_exists(&user).await;

    Ok(())
}

#[laravel::test]
async fn a_contract_is_kept_ten_years_and_a_clinical_record_twenty(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let contract = create!(Patient::factory() { user: &user }).await?;
    signed(&contract, PatientAgreementType::ContratoPrestacaoServicos, 11).await?;
    let anamnese = create!(Patient::factory() { user: &user }).await?;
    signed(&anamnese, PatientAgreementType::Anamnese, 11).await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("retainedPatients", 1);

    Ok(())
}

#[laravel::test]
async fn records_past_their_retention_period_do_not_keep_the_account(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    signed(&patient, PatientAgreementType::Anamnese, 21).await?;

    app.delete("/settings/account")
        .acting_as(&user)
        .form([("password", "password")])
        .await
        .assert_redirect_to("/");

    app.assert_model_missing(&user).await;

    Ok(())
}

#[laravel::test]
async fn another_professionals_records_do_not_count(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let colleague = Patient::factory().create().await?;
    signed(&colleague, PatientAgreementType::Anamnese, 0).await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("retainedPatients", 0);

    Ok(())
}

#[laravel::test]
async fn the_password_must_match(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.delete("/settings/account")
        .acting_as(&user)
        .form([("password", "errada")])
        .await
        .assert_invalid(&["password"]);

    app.assert_model_exists(&user).await;

    Ok(())
}

#[laravel::test]
async fn guests_cannot_delete_an_account(app: Application) {
    app.delete("/settings/account")
        .form([("password", "password")])
        .await
        .assert_redirect_to("/login");
}
