use app::models::{
    Appointment, McpCall, McpCallStatus, McpScope, McpToken, Patient, PatientAgreement, PatientAgreementType,
    Procedure, ProcedureAgreement, ProcedureCategory, SigningLinkIssuance, UnlinkedGoogleSlot, User,
};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};

fn mcp_app() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://visocare.test")
        .create()
}

/// Ten in the morning in São Paulo on Wednesday 16 September 2026.
async fn professional(app: &Application) -> laravel::Result<(User, String)> {
    app.travel_to(at("2026-09-16T13:00:00Z"));

    let user = User::factory().create().await?;
    let (_, token) = McpToken::issue(&user, "MacBook", vec![McpScope::Read]).await?;

    Ok((user, token))
}

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

async fn call(app: &Application, token: &str, tool: &str, arguments: serde_json::Value) -> TestResponse {
    let response = app
        .post("/mcp")
        .header("authorization", format!("Bearer {token}"))
        .header("mcp-protocol-version", "2025-06-18")
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": tool, "arguments": arguments },
        }))
        // After the body, whose method sets an accept header of its own.
        .header("accept", "application/json, text/event-stream")
        .await;
    response.assert_ok();

    response
}

async fn last_call() -> laravel::Result<McpCall> {
    McpCall::query().order_by(McpCall::id.desc()).first_or_fail().await
}

async fn refused_with(response: &TestResponse, code: &str) -> laravel::Result<()> {
    assert!(response.json().get("result").is_none());

    let call = last_call().await?;

    assert_eq!(call.status, McpCallStatus::Refused);
    assert_eq!(call.error_code.as_deref(), Some(code));
    assert_eq!((call.patient_id, call.patient_count), (None, None));

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_search_ignores_accents_and_tells_namesakes_apart(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let first = create!(Patient::factory().challengeable() {
        user: &user,
        name: "Camila de Souza",
        phone: "(31) 99876-4321",
        notes: "Alergia a lidocaína",
    })
    .await?;
    let second = create!(Patient::factory() { user: &user, name: "Cámila Souza Lima" }).await?;
    create!(Patient::factory() { user: &user, name: "Camila Rocha" }).await?;
    create!(Patient::factory().archived() { user: &user, name: "Camila Souza" }).await?;
    create!(Patient::factory() { name: "Camila Souza" }).await?;

    for (category, day) in [
        (ProcedureCategory::Peel, civil::date(2026, 3, 1)),
        (ProcedureCategory::BotulinumToxin, civil::date(2026, 6, 1)),
    ] {
        create!(Procedure::factory() { patient: &first, category: category, procedure_date: day }).await?;
    }
    for day in [civil::date(2026, 10, 9), civil::date(2026, 9, 25)] {
        create!(Appointment::factory().on(day, None) { user: &user, patient: &first }).await?;
    }

    let response = call(&app, &token, "search_patients", json!({ "name": "souza camila" })).await;

    response
        .assert_json_path("result.structuredContent.total", 2)
        .assert_json_path("result.structuredContent.patients.0.patient_id", first.id)
        .assert_json_path("result.structuredContent.patients.0.phone_hint", "(31) 9****-4321")
        .assert_json_path(
            "result.structuredContent.patients.0.last_procedure.category",
            "Toxina Botulínica",
        )
        .assert_json_path("result.structuredContent.patients.0.last_procedure.date", "2026-06-01")
        .assert_json_path("result.structuredContent.patients.0.next_visit_on", "2026-09-25")
        .assert_json_path("result.structuredContent.patients.1.patient_id", second.id)
        .assert_json_count_at("result.structuredContent.patients", 2)
        .assert_dont_see("529.982.247-25")
        .assert_dont_see("99876")
        .assert_dont_see("Rua das Flores")
        .assert_dont_see("1990-05-17")
        .assert_dont_see("lidocaína");

    let call = last_call().await?;

    assert_eq!(call.tool, "search_patients");
    assert_eq!(call.status, McpCallStatus::Ok);
    assert_eq!((call.patient_id, call.patient_count), (None, Some(2)));

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn patients_are_listed_twenty_to_a_page(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    for number in 0..21 {
        create!(Patient::factory() { user: &user, name: format!("Ana {number:02}") }).await?;
    }
    create!(Patient::factory() { user: &user, name: "Ágata Reis" }).await?;
    create!(Patient::factory().archived() { user: &user }).await?;
    Patient::factory().create().await?;

    call(&app, &token, "search_patients", json!({}))
        .await
        .assert_json_path("result.structuredContent.total", 22)
        .assert_json_path("result.structuredContent.page", 1)
        .assert_json_path("result.structuredContent.pages", 2)
        .assert_json_path("result.structuredContent.patients.0.name", "Ágata Reis")
        .assert_json_count_at("result.structuredContent.patients", 20);
    assert_eq!(last_call().await?.patient_count, Some(20));

    call(&app, &token, "search_patients", json!({ "page": 2 }))
        .await
        .assert_json_path("result.structuredContent.patients.1.name", "Ana 20")
        .assert_json_count_at("result.structuredContent.patients", 2);

    call(&app, &token, "search_patients", json!({ "name": "ana", "page": 2 }))
        .await
        .assert_json_path("result.structuredContent.total", 21)
        .assert_json_count_at("result.structuredContent.patients", 1);

    call(&app, &token, "search_patients", json!({ "page": 3 }))
        .await
        .assert_json_path("result.structuredContent.total", 22)
        .assert_json_count_at("result.structuredContent.patients", 0);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_search_that_makes_no_sense_is_refused(app: Application) -> laravel::Result<()> {
    let (_, token) = professional(&app).await?;

    for (arguments, code) in [
        (json!({ "name": " a " }), "name_too_short"),
        (json!({ "page": 0 }), "invalid_page"),
        (json!({ "page": i64::MIN }), "invalid_page"),
    ] {
        refused_with(&call(&app, &token, "search_patients", arguments).await, code).await?;
    }

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn arguments_that_do_not_fit_are_refused_without_quoting_them(app: Application) -> laravel::Result<()> {
    let (_, token) = professional(&app).await?;

    let response = call(
        &app,
        &token,
        "get_patient_documents",
        json!({ "patient_id": "Camila Souza" }),
    )
    .await;

    response.assert_dont_see("Camila");
    refused_with(&response, "invalid_arguments").await
}

#[laravel::test(app = mcp_app)]
async fn the_agenda_shows_today_when_no_day_is_given(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let today = civil::date(2026, 9, 16);
    let signed = create!(Patient::factory() { user: &user, name: "Em Dia" }).await?;
    for kind in PatientAgreementType::CLINICAL {
        create!(PatientAgreement::factory() { patient: &signed, kind: kind, signed_at: laravel::now() }).await?;
    }
    let unsigned = create!(Patient::factory() { user: &user, name: "Com Pendência" }).await?;

    create!(Appointment::factory().on(today, Some(civil::time(14, 30, 0, 0))) {
        user: &user,
        patient: &unsigned,
        category: ProcedureCategory::BotulinumToxin,
    })
    .await?;
    create!(Appointment::factory().on(today, Some(civil::time(9, 0, 0, 0))) {
        user: &user,
        patient: &signed,
        confirmed_at: laravel::now(),
    })
    .await?;
    create!(Appointment::factory().on(today.tomorrow()?, None) { user: &user, patient: &signed }).await?;
    Appointment::factory().on(today, None).create().await?;
    UnlinkedGoogleSlot::factory().recycle(&user).create().await?;
    UnlinkedGoogleSlot::factory().create().await?;

    let response = call(&app, &token, "get_agenda", json!({})).await;

    response
        .assert_json_path("result.structuredContent.today.date", "2026-09-16")
        .assert_json_path("result.structuredContent.to.weekday", "quarta-feira")
        .assert_json_path("result.structuredContent.visits.0.patient_name", "Em Dia")
        .assert_json_path("result.structuredContent.visits.0.time", "09:00")
        .assert_json_path("result.structuredContent.visits.0.status", "Confirmado")
        .assert_json_path("result.structuredContent.visits.0.pending_terms", false)
        .assert_json_path("result.structuredContent.visits.1.patient_id", unsigned.id)
        .assert_json_path("result.structuredContent.visits.1.time", "14:30")
        .assert_json_path("result.structuredContent.visits.1.title", "Toxina Botulínica")
        .assert_json_path("result.structuredContent.visits.1.status", "Agendado")
        .assert_json_path("result.structuredContent.visits.1.pending_terms", true)
        .assert_json_count_at("result.structuredContent.visits", 2)
        .assert_json_path(
            "result.structuredContent.unlinked_google_events.0.title",
            "Consulta externa",
        )
        .assert_json_path("result.structuredContent.unlinked_google_events.0.time", "15:00")
        .assert_json_count_at("result.structuredContent.unlinked_google_events", 1);

    assert_eq!(last_call().await?.patient_count, Some(2));

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn the_agenda_covers_a_period_with_the_returns_expected_in_it(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user, name: "Camila Souza" }).await?;
    create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
        procedure_date: civil::date(2026, 6, 1),
    })
    .await?;
    let expected = app::support::returns::ReturnProjection::for_patient(&patient, None).await?[0].expected_return;

    call(
        &app,
        &token,
        "get_agenda",
        json!({ "from": expected.yesterday()?.to_string(), "to": expected.to_string() }),
    )
    .await
    .assert_json_path("result.structuredContent.visits", json!([]))
    .assert_json_path("result.structuredContent.expected_returns.0.patient_id", patient.id)
    .assert_json_path(
        "result.structuredContent.expected_returns.0.day.date",
        expected.to_string(),
    )
    .assert_json_path(
        "result.structuredContent.expected_returns.0.category",
        "Toxina Botulínica",
    );

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn the_agenda_refuses_periods_it_cannot_show(app: Application) -> laravel::Result<()> {
    let (_, token) = professional(&app).await?;

    for (from, to, code) in [
        ("16/09/2026", "2026-09-17", "invalid_date"),
        ("2026-09-17", "2026-09-16", "invalid_period"),
        ("2026-09-01", "2026-10-02", "period_too_long"),
    ] {
        let response = call(&app, &token, "get_agenda", json!({ "from": from, "to": to })).await;

        refused_with(&response, code).await?;
    }

    call(
        &app,
        &token,
        "get_agenda",
        json!({ "from": "2026-10-01", "to": "2026-10-31" }),
    )
    .await
    .assert_json_path("result.structuredContent.to.weekday", "sábado");

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn documents_are_listed_as_signed_or_pending(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
        // Still the 15th in São Paulo.
        signed_at: at("2026-09-16T01:00:00Z"),
    })
    .await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPrestacaoServicos,
    })
    .await?;
    create!(SigningLinkIssuance::factory() {
        issued_by: &user,
        patient: &patient,
        document_type: "image-authorization",
        model_id: patient.id,
    })
    .await?;
    let lips = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::LipsFilling,
        procedure_date: civil::date(2026, 9, 10),
    })
    .await?;
    let toxin = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
        procedure_date: civil::date(2026, 9, 1),
    })
    .await?;
    create!(ProcedureAgreement::factory() { procedure: &toxin, signed_at: laravel::now() }).await?;
    create!(Procedure::factory() { patient: &patient, category: ProcedureCategory::Other }).await?;

    let response = call(
        &app,
        &token,
        "get_patient_documents",
        json!({ "patient_id": patient.id }),
    )
    .await;

    response
        .assert_json_path("result.structuredContent.missing_for_links", json!([]))
        .assert_json_path("result.structuredContent.documents.0.title", "Anamnese")
        .assert_json_path("result.structuredContent.documents.0.status", "signed")
        .assert_json_path("result.structuredContent.documents.0.signed_on", "2026-09-15")
        .assert_json_path("result.structuredContent.documents.1.status", "pending")
        .assert_json_path("result.structuredContent.documents.1.has_live_link", true)
        .assert_json_path(
            "result.structuredContent.documents.2.title",
            "Contrato de Prestação de Serviços",
        )
        .assert_json_path("result.structuredContent.documents.2.status", "pending")
        .assert_json_path("result.structuredContent.documents.2.has_live_link", false)
        .assert_json_path("result.structuredContent.documents.3.procedure.procedure_id", lips.id)
        .assert_json_path("result.structuredContent.documents.3.status", "pending")
        .assert_json_path("result.structuredContent.documents.4.procedure.procedure_id", toxin.id)
        .assert_json_path("result.structuredContent.documents.4.status", "signed")
        .assert_json_count_at("result.structuredContent.documents", 5)
        .assert_dont_see("529.982.247-25")
        .assert_dont_see("/assinar/");

    let call = last_call().await?;

    assert_eq!((call.patient_id, call.patient_count), (Some(patient.id), None));

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn an_incomplete_record_says_what_a_link_still_needs(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user }).await?;

    call(
        &app,
        &token,
        "get_patient_documents",
        json!({ "patient_id": patient.id }),
    )
    .await
    .assert_json_path("result.structuredContent.missing_for_links", json!(["birth_date"]))
    .assert_json_path("result.structuredContent.documents.0.status", "missing_data");

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn documents_of_patients_out_of_reach_are_refused(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let foreign = Patient::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;

    for patient_id in [foreign.id, archived.id, 999_999] {
        let response = call(
            &app,
            &token,
            "get_patient_documents",
            json!({ "patient_id": patient_id }),
        )
        .await;

        refused_with(&response, "patient_not_found").await?;
    }

    Ok(())
}
