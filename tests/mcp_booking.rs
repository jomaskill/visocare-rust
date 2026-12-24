use app::jobs::google_calendar::ExportAppointmentToGoogle;
use app::models::{
    Appointment, AppointmentOrigin, AppointmentVisitType, GoogleCalendarConnection, McpCall, McpCallStatus, McpScope,
    McpToken, Patient, PatientAgreement, PatientAgreementType, ProcedureCategory, User,
};
use laravel::model::create;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::Value;

const KEY: &str = "0b8f3c52-6f0e-4f5e-9d53-0d9c6a1c7e11";
const FRIDAY: civil::Date = civil::date(2026, 9, 18);

fn mcp_app() -> Application {
    app::testing::configure()
        .with_envs([("MCP_ENABLED", "true"), ("APP_URL", "https://visocare.test")])
        .create()
}

/// Ten in the morning in São Paulo on Wednesday 16 September 2026.
async fn professional(app: &Application) -> laravel::Result<(User, String)> {
    app.travel_to("2026-09-16T13:00:00Z".parse::<Timestamp>()?);

    let user = User::factory().create().await?;
    let (_, token) = McpToken::issue(&user, "MacBook", vec![McpScope::Read, McpScope::Write]).await?;

    Ok((user, token))
}

fn booking(patient: &Patient) -> Value {
    json!({
        "patient_id": patient.id,
        "patient_name": patient.name,
        "date": "2026-09-18",
        "weekday": "sexta-feira",
        "time": "10:00",
        "duration_minutes": 60,
        "visit_type": "procedimento",
        "category": "toxina_botulinica",
        "request_key": KEY,
    })
}

fn with(mut booking: Value, field: &str, value: Value) -> Value {
    booking[field] = value;
    booking
}

async fn book(app: &Application, token: &str, arguments: Value) -> TestResponse {
    let response = app
        .post("/mcp")
        .header("authorization", format!("Bearer {token}"))
        .header("mcp-protocol-version", "2025-06-18")
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "book_appointment", "arguments": arguments },
        }))
        // After the body, whose method sets an accept header of its own.
        .header("accept", "application/json, text/event-stream")
        .await;
    response.assert_ok();

    response
}

async fn refused_with(response: &TestResponse, code: &str) -> laravel::Result<()> {
    response.assert_json_missing_path("result");

    let call = McpCall::query().order_by(McpCall::id.desc()).first_or_fail().await?;

    assert_eq!(call.status, McpCallStatus::Refused);
    assert_eq!(call.error_code.as_deref(), Some(code));
    assert_eq!((call.request_key, call.record_id), (None, None));

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_visit_is_booked_and_logged(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user, name: "Camila Souza" }).await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
        signed_at: laravel::now(),
    })
    .await?;
    GoogleCalendarConnection::factory().recycle(&user).create().await?;

    let response = book(&app, &token, booking(&patient)).await;

    let visit = Appointment::query().first_or_fail().await?;

    assert_eq!((visit.user_id, visit.patient_id), (user.id, patient.id));
    assert_eq!(visit.scheduled_on, FRIDAY);
    assert_eq!(visit.local_time()?.as_deref(), Some("10:00"));
    assert_eq!(visit.duration_minutes, 60);
    assert_eq!(visit.visit_type, AppointmentVisitType::Procedimento);
    assert_eq!(visit.category, Some(ProcedureCategory::BotulinumToxin));
    assert_eq!(visit.origin, AppointmentOrigin::Scheduled);
    assert!(visit.google_sync_pending_at.is_some());
    queue.assert_pushed_where::<ExportAppointmentToGoogle>(|job| job.appointment_id == visit.id);

    response
        .assert_json_path("result.structuredContent.appointment_id", visit.id)
        .assert_json_path("result.structuredContent.already_booked", false)
        .assert_json_path("result.structuredContent.patient_name", "Camila Souza")
        .assert_json_path("result.structuredContent.day.weekday", "sexta-feira")
        .assert_json_path("result.structuredContent.time", "10:00")
        .assert_json_path("result.structuredContent.title", "Toxina Botulínica")
        .assert_json_path("result.structuredContent.in_the_past", false)
        .assert_json_path("result.structuredContent.clash", json!(null))
        .assert_json_path(
            "result.structuredContent.pending_terms",
            json!(["Autorização de Uso de Imagem"]),
        );

    assert_eq!(McpCall::query().count().await?, 1);
    let call = McpCall::query().first_or_fail().await?;

    assert_eq!(
        (call.tool.as_str(), call.status),
        ("book_appointment", McpCallStatus::Ok)
    );
    assert_eq!(call.patient_id, Some(patient.id));
    assert_eq!(
        (call.record_type.as_deref(), call.record_id),
        (Some("appointment"), Some(visit.id))
    );
    assert!(call.request_key.is_some_and(|key| key.len() == 64 && key != KEY));

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_visit_without_a_time_holds_the_day(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    let arguments = with(booking(&patient), "time", json!(null));
    let arguments = with(arguments, "category", json!(null));

    book(&app, &token, with(arguments, "visit_type", json!("avaliacao")))
        .await
        .assert_json_path("result.structuredContent.time", json!(null))
        .assert_json_path("result.structuredContent.title", "Avaliação");

    assert!(Appointment::query().first_or_fail().await?.is_untimed());

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_clash_is_reported_and_does_not_stop_the_booking(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let other = create!(Patient::factory() { user: &user, name: "Beatriz Nunes" }).await?;
    create!(Appointment::factory().on(FRIDAY, Some(civil::time(9, 30, 0, 0))) { user: &user, patient: &other }).await?;

    book(&app, &token, booking(&patient))
        .await
        .assert_json_path("result.structuredContent.clash.patient_name", "Beatriz Nunes")
        .assert_json_path("result.structuredContent.clash.time", "09:30");

    assert_eq!(Appointment::query().count().await?, 2);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_day_already_over_is_pointed_out(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    let arguments = with(booking(&patient), "date", json!("2026-09-15"));

    book(&app, &token, with(arguments, "weekday", json!("Terca")))
        .await
        .assert_json_path("result.structuredContent.in_the_past", true)
        .assert_json_path("result.structuredContent.day.weekday", "terça-feira");

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_repeated_call_books_nothing_new(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    book(&app, &token, booking(&patient)).await;
    let visit = Appointment::query().first_or_fail().await?;

    book(&app, &token, booking(&patient))
        .await
        .assert_json_path("result.structuredContent.already_booked", true)
        .assert_json_path("result.structuredContent.appointment_id", visit.id)
        .assert_json_path("result.structuredContent.clash", json!(null));

    assert_eq!(Appointment::query().count().await?, 1);
    assert_eq!(
        McpCall::query()
            .filter(McpCall::status.eq(McpCallStatus::Ok))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_key_already_used_does_not_pass_for_another_booking(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let other = create!(Patient::factory() { user: &user }).await?;

    book(&app, &token, booking(&patient)).await;

    for arguments in [with(booking(&patient), "time", json!("11:00")), booking(&other)] {
        refused_with(&book(&app, &token, arguments).await, "request_key_used").await?;
    }

    assert_eq!(Appointment::query().count().await?, 1);

    let (_, colleague_token) = professional(&app).await?;
    let colleague = User::query().order_by(User::id.desc()).first_or_fail().await?;
    let theirs = create!(Patient::factory() { user: &colleague }).await?;

    book(&app, &colleague_token, booking(&theirs))
        .await
        .assert_json_path("result.structuredContent.already_booked", false);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_booking_that_makes_no_sense_is_refused(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user, name: "Camila Souza" }).await?;

    for (field, value, code) in [
        ("date", json!("18/09/2026"), "invalid_date"),
        ("weekday", json!("quinta-feira"), "weekday_mismatch"),
        ("weekday", json!(""), "weekday_mismatch"),
        ("time", json!("10h"), "invalid_time"),
        ("duration_minutes", json!(4), "invalid_duration"),
        ("duration_minutes", json!(721), "invalid_duration"),
        ("patient_name", json!("Camila Rocha"), "patient_mismatch"),
        ("request_key", json!("1"), "invalid_request_key"),
        ("visit_type", json!("outro"), "invalid_arguments"),
    ] {
        refused_with(&book(&app, &token, with(booking(&patient), field, value)).await, code).await?;
    }

    assert_eq!(Appointment::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn patients_out_of_reach_cannot_be_booked(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let foreign = Patient::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;

    for patient in [&foreign, &archived] {
        refused_with(&book(&app, &token, booking(patient)).await, "patient_not_found").await?;
    }

    assert_eq!(Appointment::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_read_only_token_cannot_book(app: Application) -> laravel::Result<()> {
    let (user, _) = professional(&app).await?;
    let (_, token) = McpToken::issue(&user, "Leitura", vec![McpScope::Read]).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    refused_with(&book(&app, &token, booking(&patient)).await, "missing_scope").await?;

    assert_eq!(Appointment::query().count().await?, 0);

    Ok(())
}
