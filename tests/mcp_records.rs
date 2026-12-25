use app::models::{
    Appointment, AppointmentOrigin, AppointmentOutcome, McpCall, McpCallStatus, McpScope, McpToken, Patient,
    PatientFollowUpStatus, PaymentMethod, Procedure, ProcedureCategory, User,
};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::Value;

const KEY: &str = "0b8f3c52-6f0e-4f5e-9d53-0d9c6a1c7e11";
const OTHER_KEY: &str = "5d0c1c1e-3b0a-4a55-8f0e-2f6f2d1b9a42";
const TUESDAY: civil::Date = civil::date(2026, 9, 15);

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

fn with(mut arguments: Value, field: &str, value: Value) -> Value {
    arguments[field] = value;
    arguments
}

fn botox(patient: &Patient) -> Value {
    json!({
        "patient_id": patient.id,
        "patient_name": patient.name,
        "category": "toxina_botulinica",
        "date": "2026-09-15",
        "weekday": "terça-feira",
        "request_key": KEY,
    })
}

async fn call(app: &Application, token: &str, tool: &str, arguments: Value) -> TestResponse {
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
    response.assert_json_missing_path("result");

    let call = last_call().await?;

    assert_eq!(call.status, McpCallStatus::Refused);
    assert_eq!(call.error_code.as_deref(), Some(code));
    assert_eq!((call.request_key, call.record_id), (None, None));

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_patient_is_added_and_logged(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;

    let response = call(
        &app,
        &token,
        "create_patient",
        json!({
            "name": " Camila Souza ",
            "phone": "(31) 99999-0001",
            "cpf": "52998224725",
            "birth_date": "1990-05-17",
            "cep": "01001000",
            "uf": "SP",
            "request_key": KEY,
        }),
    )
    .await;

    let patient = Patient::query().first_or_fail().await?;

    assert_eq!(patient.user_id, Some(user.id));
    assert_eq!(patient.name, "Camila Souza");
    assert_eq!(patient.slug.as_deref(), Some("camila-souza"));
    assert_eq!(patient.cpf.as_deref(), Some("529.982.247-25"));
    assert_eq!(patient.birth_date, Some(civil::date(1990, 5, 17)));
    assert_eq!(patient.cep.as_deref(), Some("01001-000"));
    assert_eq!(patient.uf.as_deref(), Some("SP"));

    response
        .assert_json_path("result.structuredContent.patient_id", patient.id)
        .assert_json_path("result.structuredContent.already_created", false)
        .assert_json_path("result.structuredContent.missing_for_links", json!([]))
        .assert_json_count_at("result.structuredContent.pending_terms", 2)
        .assert_dont_see("529.982")
        .assert_dont_see("1990-05-17");

    assert_eq!(McpCall::query().count().await?, 1);
    let logged = last_call().await?;

    assert_eq!(logged.patient_id, Some(patient.id));
    assert_eq!(
        (logged.record_type.as_deref(), logged.record_id),
        (Some("patient"), Some(patient.id))
    );

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_similar_name_is_asked_about_first(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    create!(Patient::factory() { user: &user, name: "Cámila Souza Lima" }).await?;
    create!(Patient::factory() { name: "Beatriz Nunes" }).await?;

    let camila = json!({ "name": "camila souza", "request_key": KEY });
    refused_with(
        &call(&app, &token, "create_patient", camila.clone()).await,
        "similar_patient_exists",
    )
    .await?;

    call(
        &app,
        &token,
        "create_patient",
        with(camila, "is_somebody_else", json!(true)),
    )
    .await
    .assert_json_path("result.structuredContent.already_created", false);

    // Only the professional's own patients count.
    call(
        &app,
        &token,
        "create_patient",
        json!({ "name": "Beatriz Nunes", "request_key": OTHER_KEY }),
    )
    .await
    .assert_json_path(
        "result.structuredContent.missing_for_links",
        json!(["cpf", "birth_date"]),
    );

    assert_eq!(Patient::query().filter(Patient::for_user(&user)).count().await?, 3);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_repeated_call_adds_no_second_patient(app: Application) -> laravel::Result<()> {
    let (_, token) = professional(&app).await?;
    let camila = json!({ "name": "Camila Souza", "request_key": KEY });

    call(&app, &token, "create_patient", camila.clone()).await;
    let patient = Patient::query().first_or_fail().await?;

    call(&app, &token, "create_patient", camila.clone())
        .await
        .assert_json_path("result.structuredContent.already_created", true)
        .assert_json_path("result.structuredContent.patient_id", patient.id);

    refused_with(
        &call(
            &app,
            &token,
            "create_patient",
            with(camila, "name", json!("Beatriz Nunes")),
        )
        .await,
        "request_key_used",
    )
    .await?;

    assert_eq!(Patient::query().count().await?, 1);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_patient_is_checked_like_on_the_form(app: Application) -> laravel::Result<()> {
    let (_, token) = professional(&app).await?;

    for (field, value, code) in [
        ("name", json!("  "), "invalid_name"),
        ("phone", json!("9".repeat(51)), "invalid_phone"),
        ("cpf", json!("111.111.111-11"), "invalid_cpf"),
        ("birth_date", json!("17/05/1990"), "invalid_date"),
        ("birth_date", json!("2999-01-01"), "invalid_birth_date"),
        ("birth_date", json!("1095-01-01"), "invalid_birth_date"),
        ("cep", json!("0100"), "invalid_cep"),
        ("numero", json!("1".repeat(21)), "invalid_address"),
        ("uf", json!("XX"), "invalid_arguments"),
        ("request_key", json!("1"), "invalid_request_key"),
    ] {
        let camila = json!({ "name": "Camila Souza", "request_key": KEY });

        refused_with(
            &call(&app, &token, "create_patient", with(camila, field, value)).await,
            code,
        )
        .await?;
    }

    assert_eq!(Patient::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn missing_details_are_filled_in(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() {
        user: &user,
        name: "Camila Souza",
        cpf: "52998224725",
        notes: "Alergia a lidocaína",
    })
    .await?;
    let details = json!({
        "patient_id": patient.id,
        "patient_name": "Camila Souza",
        "cpf": "529.982.247-25",
        "birth_date": "1990-05-17",
        "cidade": "São Paulo",
    });

    call(&app, &token, "complete_patient_identity", details.clone())
        .await
        .assert_json_path("result.structuredContent.added", json!(["birth_date", "cidade"]))
        .assert_json_path("result.structuredContent.missing_for_links", json!([]))
        .assert_json_path(
            "result.structuredContent.missing_for_contract",
            json!(["cep", "logradouro", "numero", "bairro", "uf"]),
        );

    let logged = last_call().await?;
    assert_eq!(
        (logged.patient_id, logged.record_id),
        (Some(patient.id), Some(patient.id))
    );

    call(&app, &token, "complete_patient_identity", details)
        .await
        .assert_json_path("result.structuredContent.added", json!([]));

    let patient = Patient::find_or_fail(patient.id).await?;

    assert_eq!(patient.cpf.as_deref(), Some("52998224725"));
    assert_eq!(patient.birth_date, Some(civil::date(1990, 5, 17)));
    assert_eq!(patient.cidade.as_deref(), Some("São Paulo"));
    assert_eq!(patient.notes.as_deref(), Some("Alergia a lidocaína"));

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn details_on_file_are_never_replaced(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory().with_address() { user: &user }).await?;
    let about = json!({ "patient_id": patient.id, "patient_name": patient.name });

    let moved = with(about.clone(), "numero", json!("999"));
    refused_with(
        &call(
            &app,
            &token,
            "complete_patient_identity",
            with(moved, "birth_date", json!("1990-05-17")),
        )
        .await,
        "already_on_file",
    )
    .await?;
    refused_with(
        &call(&app, &token, "complete_patient_identity", about).await,
        "nothing_to_add",
    )
    .await?;

    let patient = Patient::find_or_fail(patient.id).await?;

    assert_eq!((patient.numero.as_deref(), patient.birth_date), (Some("123"), None));

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_procedure_is_recorded_as_a_walk_in(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() {
        user: &user,
        follow_up_status: PatientFollowUpStatus::SemInteresse,
    })
    .await?;

    let arguments = with(botox(&patient), "price", json!("1.500,00"));
    let arguments = with(arguments, "payment_method", json!("pix"));
    let arguments = with(arguments, "paid", json!(true));
    let arguments = with(arguments, "description", json!("20U na testa"));
    let response = call(&app, &token, "record_procedure", arguments.clone()).await;

    let procedure = Procedure::query().first_or_fail().await?;
    let visit = Appointment::query().first_or_fail().await?;

    assert_eq!(procedure.patient_id, patient.id);
    assert_eq!(procedure.category, ProcedureCategory::BotulinumToxin);
    assert_eq!(procedure.title, "Toxina Botulínica");
    assert_eq!(procedure.procedure_date, TUESDAY);
    assert_eq!(procedure.price, Some(150_000));
    assert_eq!(procedure.payment_method, Some(PaymentMethod::Pix));
    assert!(procedure.is_paid());
    assert_eq!(procedure.description.as_deref(), Some("20U na testa"));
    assert_eq!(visit.procedure_id, Some(procedure.id));
    assert_eq!(visit.origin, AppointmentOrigin::AutoFromProcedure);
    assert_eq!(
        Patient::find_or_fail(patient.id).await?.follow_up_status,
        PatientFollowUpStatus::AContatar
    );

    response
        .assert_json_path("result.structuredContent.procedure_id", procedure.id)
        .assert_json_path("result.structuredContent.already_recorded", false)
        .assert_json_path("result.structuredContent.price", "R$ 1.500,00")
        .assert_json_path("result.structuredContent.appointment_id", visit.id)
        .assert_json_path("result.structuredContent.visit_was_added", true)
        .assert_json_path("result.structuredContent.has_consent_term", true)
        .assert_json_count_at("result.structuredContent.pending_terms", 2);

    let logged = last_call().await?;
    assert_eq!(
        (logged.record_type.as_deref(), logged.record_id),
        (Some("procedure"), Some(procedure.id))
    );

    call(&app, &token, "record_procedure", arguments.clone())
        .await
        .assert_json_path("result.structuredContent.already_recorded", true)
        .assert_json_path("result.structuredContent.appointment_id", visit.id);
    refused_with(
        &call(&app, &token, "record_procedure", with(arguments, "price", json!("900"))).await,
        "request_key_used",
    )
    .await?;

    assert_eq!(Procedure::query().count().await?, 1);
    assert_eq!(Appointment::query().count().await?, 1);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_procedure_takes_the_visit_it_was_performed_at(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let visit = create!(Appointment::factory().on(TUESDAY, Some(civil::time(10, 0, 0, 0))) {
        user: &user,
        patient: &patient,
    })
    .await?;

    refused_with(
        &call(&app, &token, "record_procedure", botox(&patient)).await,
        "visit_on_that_day",
    )
    .await?;

    let at_the_visit = with(botox(&patient), "appointment_id", json!(visit.id));

    call(&app, &token, "record_procedure", at_the_visit.clone())
        .await
        .assert_json_path("result.structuredContent.appointment_id", visit.id)
        .assert_json_path("result.structuredContent.visit_was_added", false);

    let visit = Appointment::find_or_fail(visit.id).await?;
    assert_eq!(visit.outcome, Some(AppointmentOutcome::Compareceu));
    assert!(visit.procedure_id.is_some());

    // A retry finds the visit taken by its own procedure, not by another.
    call(&app, &token, "record_procedure", at_the_visit.clone())
        .await
        .assert_json_path("result.structuredContent.already_recorded", true);
    refused_with(
        &call(
            &app,
            &token,
            "record_procedure",
            with(at_the_visit, "request_key", json!(OTHER_KEY)),
        )
        .await,
        "visit_unavailable",
    )
    .await?;

    assert_eq!(Procedure::query().count().await?, 1);
    assert_eq!(Appointment::query().count().await?, 1);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_second_visit_on_the_day_is_added_when_meant(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    create!(Appointment::factory().on(TUESDAY, None) { user: &user, patient: &patient }).await?;

    call(
        &app,
        &token,
        "record_procedure",
        with(botox(&patient), "is_another_visit", json!(true)),
    )
    .await
    .assert_json_path("result.structuredContent.visit_was_added", true);

    assert_eq!(Appointment::query().count().await?, 2);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_procedure_that_makes_no_sense_is_refused(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user, name: "Camila Souza" }).await?;
    let other = create!(Patient::factory() { user: &user }).await?;
    let theirs = create!(Appointment::factory().on(TUESDAY, None) { user: &user, patient: &other }).await?;

    for (field, value, code) in [
        ("weekday", json!("sexta-feira"), "weekday_mismatch"),
        ("price", json!("mil reais"), "invalid_price"),
        ("title", json!("a".repeat(256)), "text_too_long"),
        ("patient_name", json!("Camila Rocha"), "patient_mismatch"),
        ("appointment_id", json!(theirs.id), "visit_unavailable"),
        ("category", json!("botox"), "invalid_arguments"),
    ] {
        refused_with(
            &call(&app, &token, "record_procedure", with(botox(&patient), field, value)).await,
            code,
        )
        .await?;
    }

    let tomorrow = with(botox(&patient), "date", json!("2026-09-17"));
    refused_with(
        &call(
            &app,
            &token,
            "record_procedure",
            with(tomorrow, "weekday", json!("quinta-feira")),
        )
        .await,
        "not_performed_yet",
    )
    .await?;

    assert_eq!(Procedure::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn records_out_of_reach_stay_untouched(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let (_, read_only) = McpToken::issue(&user, "Leitura", vec![McpScope::Read]).await?;
    let foreign = Patient::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;

    for patient in [&foreign, &archived] {
        let about = json!({ "patient_id": patient.id, "patient_name": patient.name, "cidade": "Santos" });

        for (tool, arguments) in [
            ("record_procedure", botox(patient)),
            ("complete_patient_identity", about),
        ] {
            refused_with(&call(&app, &token, tool, arguments.clone()).await, "patient_not_found").await?;
            refused_with(&call(&app, &read_only, tool, arguments).await, "missing_scope").await?;
        }
    }

    refused_with(
        &call(
            &app,
            &read_only,
            "create_patient",
            json!({ "name": "Camila Souza", "request_key": KEY }),
        )
        .await,
        "missing_scope",
    )
    .await?;

    assert_eq!(Patient::query().count().await?, 2);
    assert_eq!(Procedure::query().count().await?, 0);

    Ok(())
}
