use app::actions::erasure::{self, PatientHasGoogleCalendarEvents, PatientRecordsAreRetained};
use app::models::{
    Appointment, Patient, PatientAgreement, PatientAgreementType, PatientContact, PatientErasure, Procedure,
    ProcedureAgreement, SignatureEvent, User,
};
use app::support::retention;
use app::support::storage::DOCUMENTS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

/// An archived patient holding a signed image authorization, its evidence and
/// the archived PDF.
async fn archived_with_signed_document(user: &User) -> laravel::Result<(Patient, SignatureEvent)> {
    let patient = create!(Patient::factory().challengeable().archived() { user: user }).await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ImageAuthorization,
        signed_at: laravel::now(),
    })
    .await?;
    let event = create!(SignatureEvent::factory() { patient: &patient, user: user }).await?;

    storage::disk(&event.storage_disk)?
        .put(&event.storage_path, b"%PDF-1.4 assinado".to_vec())
        .await?;

    Ok((patient, event))
}

#[laravel::test]
async fn the_retention_window_runs_from_the_most_recent_signature(_app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
        signed_at: at("2020-01-10T00:00:00Z"),
    })
    .await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPrestacaoServicos,
        signed_at: at("2024-06-01T00:00:00Z"),
    })
    .await?;

    assert_eq!(retention::ends_for(&patient).await?, Some(at("2040-01-10T00:00:00Z")));

    Ok(())
}

#[laravel::test]
async fn a_procedure_consent_keeps_the_record_for_twenty_years(_app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    create!(ProcedureAgreement::factory() {
        procedure: &procedure,
        signed_at: at("2025-03-01T12:00:00Z"),
    })
    .await?;
    create!(PatientAgreement::factory() { patient: &patient, signed_at: None::<Timestamp> }).await?;

    assert_eq!(retention::ends_for(&patient).await?, Some(at("2045-03-01T12:00:00Z")));
    assert_eq!(retention::ends_for(&Patient::factory().create().await?).await?, None);

    Ok(())
}

#[laravel::test]
async fn purging_is_refused_while_the_record_is_still_retained(app: Application) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let (patient, event) = archived_with_signed_document(&user).await?;

    let error = erasure::purge(patient.clone(), Some(&user))
        .await
        .expect_err("the record is inside its retention period");

    assert!(error.is::<PatientRecordsAreRetained>());
    app.assert_model_exists(&patient).await;
    app.assert_model_exists(&event).await;
    assert_eq!(PatientErasure::query().count().await?, 0);
    documents.assert_exists(&event.storage_path).await;

    Ok(())
}

#[laravel::test]
async fn purging_after_the_retention_period_erases_the_record_and_leaves_a_tombstone(
    app: Application,
) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let (patient, event) = archived_with_signed_document(&user).await?;
    let countersigned = create!(SignatureEvent::factory() {
        patient: &patient,
        document_sha256: event.document_sha256.clone(),
    })
    .await?;
    create!(PatientContact::factory() { patient: &patient }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    let other = create!(Patient::factory() { user: &user }).await?;

    app.travel(21.years());

    let erasure = erasure::purge(patient.clone(), Some(&user)).await?;

    app.assert_model_missing(&patient).await;
    app.assert_model_missing(&procedure).await;
    app.assert_model_exists(&other).await;
    assert_eq!(SignatureEvent::query().count().await?, 0);
    assert_eq!(PatientContact::query().count().await?, 0);
    documents.assert_missing(&event.storage_path).await;

    assert_eq!(erasure.patient_id, patient.id);
    assert_eq!(erasure.erased_by_user_id, Some(user.id));
    assert!(erasure.retention_ended_at.is_some());
    assert_eq!(
        erasure.verification_codes.map(|codes| codes.0),
        Some(vec![
            event.verification_code.clone(),
            countersigned.verification_code.clone()
        ])
    );
    assert_eq!(
        erasure.document_hashes.map(|hashes| hashes.0),
        Some(vec![event.document_sha256.clone()])
    );
    assert!(PatientErasure::covers_code(&event.verification_code).await?);

    Ok(())
}

#[laravel::test]
async fn a_code_from_a_lawfully_erased_document_is_answered_honestly(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let (patient, event) = archived_with_signed_document(&user).await?;

    app.travel(21.years());
    erasure::purge(patient, Some(&user)).await?;

    app.get(format!("/verificar/{}", event.verification_code))
        .await
        .assert_status(410)
        .assert_inertia()
        .component("signatures/Erased");

    Ok(())
}

#[laravel::test]
async fn purging_waits_while_google_calendar_events_are_left_to_delete(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().archived() { user: &user }).await?;
    create!(Appointment::factory() {
        user: &user,
        patient: &patient,
        google_event_id: "visocare1v123",
    })
    .await?;

    let error = erasure::purge(patient.clone(), None)
        .await
        .expect_err("events are still in Google");

    assert!(error.is::<PatientHasGoogleCalendarEvents>());
    app.assert_model_exists(&patient).await;

    app.command("patients:purge-expired")
        .await
        .assert_successful()
        .assert_output_contains(&format!("Paciente #{} — mantido", patient.id))
        .assert_error_output_contains("0 registro(s) eliminados.");

    app.assert_model_exists(&patient).await;

    Ok(())
}

#[laravel::test]
async fn the_purge_command_leaves_retained_and_active_records_alone(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let (retained, _) = archived_with_signed_document(&user).await?;
    let active = create!(Patient::factory() { user: &user }).await?;

    app.command("patients:purge-expired")
        .await
        .assert_successful()
        .assert_error_output_contains("0 registro(s) eliminados.");

    app.assert_model_exists(&retained).await;
    app.assert_model_exists(&active).await;
    assert_eq!(SignatureEvent::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn the_purge_command_erases_archived_records_past_retention(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let (expired, _) = archived_with_signed_document(&user).await?;
    let unsigned = create!(Patient::factory().archived() { user: &user }).await?;

    app.travel(21.years());

    app.command("patients:purge-expired")
        .await
        .assert_successful()
        .assert_output_contains(&format!("Paciente #{} — guarda até", expired.id))
        .assert_output_contains(&format!(
            "Paciente #{} — guarda até sem documentos assinados",
            unsigned.id
        ))
        .assert_error_output_contains("2 registro(s) eliminados.");

    app.assert_model_missing(&expired).await;
    app.assert_model_missing(&unsigned).await;
    assert_eq!(PatientErasure::query().count().await?, 2);
    assert!(
        PatientErasure::query()
            .get()
            .await?
            .iter()
            .all(|erasure| erasure.erased_by_user_id.is_none())
    );

    Ok(())
}

#[laravel::test]
async fn a_dry_run_reports_without_erasing(app: Application) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let (patient, event) = archived_with_signed_document(&user).await?;

    app.travel(21.years());

    app.command("patients:purge-expired --dry-run")
        .await
        .assert_successful()
        .assert_output_contains(&format!("Paciente #{}", patient.id))
        .assert_error_output_contains("1 registro(s) seriam eliminados.");

    app.assert_model_exists(&patient).await;
    app.assert_model_exists(&event).await;
    assert_eq!(PatientErasure::query().count().await?, 0);
    documents.assert_exists(&event.storage_path).await;

    Ok(())
}
