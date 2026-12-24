use app::actions::erasure::{self, PatientRecordsAreRetained};
use app::jobs::google_calendar::DeleteGoogleEventsForErasedPatient;
use app::models::{
    Appointment, AppointmentRemoval, GoogleCalendarConnection, GoogleCalendarConnectionStatus, McpCall, Patient,
    PatientAgreement, PatientAgreementType, PatientContact, PatientErasure, Procedure, ProcedureAgreement,
    ProcedurePhoto, SignatureEvent, TreatmentPlan, User,
};
use app::support::retention;
use app::support::storage::{DOCUMENTS, PHOTOS};
use laravel::http::Method;
use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{queue, storage};

/// Every disk refuses a path that climbs out of its root.
const UNDELETABLE: &str = "../fora.jpg";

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

/// A photo taken at one of the patient's procedures, with its file.
async fn photographed(patient: &Patient, path: &str) -> laravel::Result<ProcedurePhoto> {
    let procedure = create!(Procedure::factory() { patient: patient }).await?;
    storage::disk(PHOTOS)?.put(path, b"foto".to_vec()).await?;

    create!(ProcedurePhoto::factory() { procedure: &procedure, storage_path: path }).await
}

/// A treatment plan marked on a photo of the patient, with its file.
async fn planned(user: &User, patient: &Patient, path: &str) -> laravel::Result<TreatmentPlan> {
    storage::disk(PHOTOS)?.put(path, b"foto".to_vec()).await?;

    create!(TreatmentPlan::factory() { user: user, patient: patient, background_image_path: path }).await
}

#[laravel::test]
async fn purging_deletes_the_patients_photos_and_no_one_elses(app: Application) -> laravel::Result<()> {
    let photos = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().archived() { user: &user }).await?;
    let other = create!(Patient::factory() { user: &user }).await?;
    let background = "user_ana/patients/maria/treatment-plans/backgrounds/bg_1.jpg";
    let others_background = "user_ana/patients/joana/treatment-plans/backgrounds/bg_2.jpg";
    let legacy = "treatment-plans/1/bg_legacy.jpg";

    photographed(&patient, "user_ana/patients/maria/procedures/antes.jpg").await?;
    photographed(&patient, "user_ana/patients/maria/procedures/depois.jpg").await?;
    planned(&user, &patient, background).await?;
    planned(&user, &patient, background).await?;
    planned(&user, &patient, legacy).await?;
    let others_photo = photographed(&other, "user_ana/patients/joana/procedures/antes.jpg").await?;
    let others_plan = planned(&user, &other, others_background).await?;

    erasure::purge(patient.clone(), Some(&user)).await?;

    app.assert_model_missing(&patient).await;
    photos
        .assert_missing("user_ana/patients/maria/procedures/antes.jpg")
        .await;
    photos
        .assert_missing("user_ana/patients/maria/procedures/depois.jpg")
        .await;
    photos.assert_missing(background).await;
    photos.assert_exists(legacy).await;

    app.assert_model_exists(&others_photo).await;
    app.assert_model_exists(&others_plan).await;
    photos.assert_exists(&others_photo.storage_path).await;
    photos.assert_exists(others_background).await;

    Ok(())
}

#[laravel::test]
async fn a_photo_that_cannot_be_deleted_stops_the_erasure(app: Application) -> laravel::Result<()> {
    let _photos = storage::fake(PHOTOS)?;
    let documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let (patient, event) = archived_with_signed_document(&user).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    let photo = create!(ProcedurePhoto::factory() {
        procedure: &procedure,
        storage_path: UNDELETABLE,
    })
    .await?;

    app.travel(21.years());

    assert!(erasure::purge(patient.clone(), Some(&user)).await.is_err());

    app.assert_model_exists(&patient).await;
    app.assert_model_exists(&photo).await;
    app.assert_model_exists(&event).await;
    documents.assert_exists(&event.storage_path).await;
    assert_eq!(PatientErasure::query().count().await?, 0);

    Ok(())
}

/// An unsigned prepaid contract whose draft is at `path`.
async fn drafted(patient: &Patient, disk: Option<&str>, path: &str) -> laravel::Result<PatientAgreement> {
    create!(PatientAgreement::factory() {
        patient: patient,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
        storage_disk: disk.map(str::to_owned),
        storage_path: path,
    })
    .await
}

#[laravel::test]
async fn purging_deletes_agreement_files_without_signature_evidence(app: Application) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let photos = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().archived() { user: &user }).await?;
    let other = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    let draft = "user_ana/patients/maria/agreements/rascunho.pdf";
    let consent = "user_ana/patients/maria/agreements/termo.pdf";
    let before_disks = "user_ana/patients/maria/agreements/antigo.pdf";
    let others_draft = "user_ana/patients/joana/agreements/rascunho.pdf";

    for path in [draft, consent, others_draft] {
        storage::disk(DOCUMENTS)?.put(path, b"%PDF-1.4".to_vec()).await?;
    }
    storage::disk(PHOTOS)?.put(before_disks, b"%PDF-1.4".to_vec()).await?;

    drafted(&patient, Some(DOCUMENTS), draft).await?;
    drafted(&patient, None, before_disks).await?;
    create!(ProcedureAgreement::factory() {
        procedure: &procedure,
        storage_disk: DOCUMENTS,
        storage_path: consent,
    })
    .await?;
    let others_contract = drafted(&other, Some(DOCUMENTS), others_draft).await?;

    erasure::purge(patient.clone(), Some(&user)).await?;

    app.assert_model_missing(&patient).await;
    documents.assert_missing(draft).await;
    documents.assert_missing(consent).await;
    photos.assert_missing(before_disks).await;

    app.assert_model_exists(&others_contract).await;
    documents.assert_exists(others_draft).await;

    Ok(())
}

#[laravel::test]
async fn a_draft_that_cannot_be_deleted_stops_the_erasure(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().archived() { user: &user }).await?;
    let contract = drafted(&patient, Some(DOCUMENTS), UNDELETABLE).await?;

    assert!(erasure::purge(patient.clone(), Some(&user)).await.is_err());

    app.assert_model_exists(&patient).await;
    app.assert_model_exists(&contract).await;
    assert_eq!(PatientErasure::query().count().await?, 0);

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

const CALENDAR: &str = "cal-purge@group.calendar.google.com";
const EVENTS_URL: &str =
    "https://www.googleapis.com/calendar/v3/calendars/cal-purge%40group.calendar.google.com/events";

fn google_configured() -> Application {
    app::testing::configure()
        .with_env("GOOGLE_CLIENT_ID", "test-client-id.apps.googleusercontent.com")
        .with_env("GOOGLE_CLIENT_SECRET", "test-client-secret")
        .create()
}

async fn connected(user: &User) -> laravel::Result<GoogleCalendarConnection> {
    create!(GoogleCalendarConnection::factory() {
        user_id: user.id,
        google_calendar_id: CALENDAR,
    })
    .await
}

async fn exported(user: &User, patient: &Patient, event_id: &str) -> laravel::Result<Appointment> {
    create!(Appointment::factory() {
        user: user,
        patient: patient,
        google_calendar_id: CALENDAR,
        google_event_id: event_id,
    })
    .await
}

async fn removed(user: &User, patient: &Patient, event_id: &str) -> laravel::Result<AppointmentRemoval> {
    create!(AppointmentRemoval::factory() {
        user_id: user.id,
        patient: patient,
        procedure_id: None::<i64>,
        google_event_id: event_id,
    })
    .await
}

fn deletion(user: &User, event_ids: &[&str]) -> DeleteGoogleEventsForErasedPatient {
    DeleteGoogleEventsForErasedPatient {
        user_id: user.id,
        calendar_id: CALENDAR.to_owned(),
        event_ids: event_ids.iter().map(|id| (*id).to_owned()).collect(),
    }
}

#[laravel::test]
async fn purging_a_patient_with_exported_appointments_queues_their_google_deletion(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connected(&user).await?;
    let patient = create!(Patient::factory().challengeable().archived() { user: &user }).await?;
    exported(&user, &patient, "event-1").await?;
    exported(&user, &patient, "event-2").await?;
    let other = create!(Patient::factory() { user: &user }).await?;
    exported(&user, &other, "event-other").await?;
    let queue = queue::fake();

    erasure::purge(patient.clone(), None).await?;

    app.assert_model_missing(&patient).await;
    queue.assert_pushed_times::<DeleteGoogleEventsForErasedPatient>(1);
    queue.assert_pushed_where::<DeleteGoogleEventsForErasedPatient>(|job| {
        job.user_id == user.id && job.calendar_id == CALENDAR && job.event_ids == ["event-1", "event-2"]
    });

    Ok(())
}

#[laravel::test]
async fn purging_a_patient_with_no_exported_appointments_queues_nothing(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connected(&user).await?;
    let patient = create!(Patient::factory().challengeable().archived() { user: &user }).await?;
    create!(Appointment::factory() { user: &user, patient: &patient }).await?;
    let queue = queue::fake();

    erasure::purge(patient, None).await?;

    queue.assert_not_pushed::<DeleteGoogleEventsForErasedPatient>();

    Ok(())
}

#[laravel::test]
async fn purging_queues_the_event_of_an_appointment_already_removed(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connected(&user).await?;
    let patient = create!(Patient::factory().challengeable().archived() { user: &user }).await?;
    removed(&user, &patient, "orphaned-removal-event").await?;
    let queue = queue::fake();

    erasure::purge(patient, None).await?;

    queue.assert_pushed_where::<DeleteGoogleEventsForErasedPatient>(|job| {
        job.user_id == user.id && job.calendar_id == CALENDAR && job.event_ids == ["orphaned-removal-event"]
    });

    Ok(())
}

#[laravel::test]
async fn a_removed_event_without_a_connection_queues_nothing(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable().archived() { user: &user }).await?;
    removed(&user, &patient, "orphaned-removal-event").await?;
    let queue = queue::fake();

    erasure::purge(patient, None).await?;

    queue.assert_not_pushed::<DeleteGoogleEventsForErasedPatient>();

    Ok(())
}

#[laravel::test]
async fn the_deletion_job_deletes_each_event_at_google(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connected(&user).await?;
    let http = client::fake()
        .with("calendar/v3/calendars/*/events/*", 204)
        .prevent_stray_requests();

    app.job(deletion(&user, &["event-1", "event-2"]))
        .await
        .assert_succeeded();

    http.assert_sent_count(2);
    for event_id in ["event-1", "event-2"] {
        http.assert_sent(|request| {
            request.method() == Method::DELETE
                && request.url() == format!("{EVENTS_URL}/{event_id}")
                && request.has_header("authorization", "Bearer access-token")
        });
    }

    Ok(())
}

#[laravel::test]
async fn events_google_no_longer_has_count_as_deleted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connected(&user).await?;
    let http = client::fake()
        .with("calendar/v3/calendars/*/events/event-1", 404)
        .with("calendar/v3/calendars/*/events/event-2", 410)
        .prevent_stray_requests();

    app.job(deletion(&user, &["event-1", "event-2"]))
        .await
        .assert_succeeded();

    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test]
async fn a_failed_deletion_fails_the_job_for_a_retry(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connected(&user).await?;
    let _http = client::fake()
        .with("calendar/v3/calendars/*/events/*", 500)
        .prevent_stray_requests();

    app.job(deletion(&user, &["event-1"])).await.assert_failed();

    Ok(())
}

#[laravel::test]
async fn a_paused_connection_releases_the_deletion_for_an_hour(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(GoogleCalendarConnection::factory() {
        user_id: user.id,
        google_calendar_id: CALENDAR,
        status: GoogleCalendarConnectionStatus::Paused,
    })
    .await?;
    let http = client::fake().prevent_stray_requests();

    app.job(deletion(&user, &["event-1", "event-2"]))
        .await
        .assert_released_after(1.hours());

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn without_the_same_calendar_connected_there_is_nothing_to_delete(app: Application) -> laravel::Result<()> {
    let disconnected = User::factory().create().await?;
    let reconnected = User::factory().create().await?;
    create!(GoogleCalendarConnection::factory() {
        user_id: reconnected.id,
        google_calendar_id: "cal-new@group.calendar.google.com",
    })
    .await?;
    let http = client::fake().prevent_stray_requests();

    app.job(deletion(&disconnected, &["event-1"])).await.assert_succeeded();
    app.job(deletion(&reconnected, &["event-1"])).await.assert_succeeded();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = google_configured)]
async fn revoked_access_pauses_the_connection_and_the_job_finishes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut connection = connected(&user).await?;
    update!(connection {
        access_token_expires_at: laravel::now().minus(1.hours()).timestamp(),
    })
    .await?;
    let http = client::fake()
        .with(
            "www.googleapis.com/oauth2/v4/token",
            client::response().status(400).json(json!({ "error": "invalid_grant" })),
        )
        .prevent_stray_requests();

    app.job(deletion(&user, &["event-1"])).await.assert_succeeded();

    http.assert_not_sent(|request| request.url().contains("calendar/v3"));
    assert_eq!(
        GoogleCalendarConnection::find_or_fail(connection.id).await?.status,
        GoogleCalendarConnectionStatus::Paused
    );

    Ok(())
}

#[laravel::test]
async fn the_purge_command_erases_patients_with_google_events_and_queues_their_deletion(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connected(&user).await?;
    let patient = create!(Patient::factory().archived() { user: &user }).await?;
    exported(&user, &patient, "event-1").await?;
    let queue = queue::fake();

    app.command("patients:purge-expired")
        .await
        .assert_successful()
        .assert_error_output_contains("1 registro(s) eliminados.");

    app.assert_model_missing(&patient).await;
    queue.assert_pushed_where::<DeleteGoogleEventsForErasedPatient>(|job| job.event_ids == ["event-1"]);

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

#[laravel::test]
async fn erasing_a_patient_unlinks_the_calls_claude_made_about_them(_app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().archived().create().await?;
    let call = create!(McpCall::factory() {
        patient: &patient,
        record_type: "procedure",
        record_id: 42,
    })
    .await?;
    let unrelated = create!(McpCall::factory() { record_type: "procedure", record_id: 43 }).await?;

    erasure::purge(patient, None).await?;

    let call = McpCall::find_or_fail(call.id).await?;

    assert_eq!((call.patient_id, call.record_type, call.record_id), (None, None, None));
    assert_eq!(McpCall::find_or_fail(unrelated.id).await?.record_id, Some(43));

    Ok(())
}
