use app::models::{
    McpCall, McpCallStatus, McpScope, McpToken, Patient, PatientAgreement, PatientAgreementType, Procedure,
    ProcedureAgreement, ProcedureCategory, SigningLinkIssuance, User,
};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::Value;

fn mcp_app() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://visocare.test")
        .create()
}

fn relaxed_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_URL", "https://visocare.test"),
            ("SIGNATURES_REQUIRE_CHALLENGE_DATA", "false"),
        ])
        .create()
}

/// Ten in the morning in São Paulo on Wednesday 16 September 2026.
async fn professional(app: &Application) -> laravel::Result<(User, String)> {
    app.travel_to("2026-09-16T13:00:00Z".parse::<Timestamp>()?);

    let user = User::factory().create().await?;
    let (_, token) = McpToken::issue(&user, "MacBook", vec![McpScope::Read, McpScope::Write]).await?;

    Ok((user, token))
}

fn about(patient: &Patient) -> Value {
    json!({ "patient_id": patient.id, "patient_name": patient.name })
}

async fn links(app: &Application, token: &str, arguments: Value) -> TestResponse {
    let response = app
        .post("/mcp")
        .header("authorization", format!("Bearer {token}"))
        .header("mcp-protocol-version", "2025-06-18")
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "create_signing_links", "arguments": arguments },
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
    assert_eq!(SigningLinkIssuance::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn every_pending_document_gets_a_link(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
        signed_at: laravel::now(),
    })
    .await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPrestacaoServicos,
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
    })
    .await?;
    create!(ProcedureAgreement::factory() { procedure: &toxin, signed_at: laravel::now() }).await?;

    let response = links(&app, &token, about(&patient)).await;

    let issued = SigningLinkIssuance::query()
        .order_by(SigningLinkIssuance::id.asc())
        .get()
        .await?;
    let [image, consent] = &issued[..] else {
        panic!("expected two links, not {}", issued.len());
    };

    assert_eq!(
        (image.document_type.as_str(), image.model_id),
        ("image-authorization", patient.id)
    );
    assert_eq!(
        (consent.document_type.as_str(), consent.model_id),
        ("procedure", lips.id)
    );
    assert_eq!(image.issued_by_user_id, Some(user.id));
    assert_eq!(image.patient_id, Some(patient.id));
    assert_eq!(image.delivered_at, None);

    response
        .assert_json_count_at("result.structuredContent.links", 2)
        .assert_json_path("result.structuredContent.links.0.url", image.signed_url()?)
        .assert_json_path("result.structuredContent.links.0.valid_until", "2026-09-23 10:00")
        .assert_json_path("result.structuredContent.links.1.url", consent.signed_url()?)
        .assert_json_path("result.structuredContent.links.1.procedure.date", "2026-09-10")
        .assert_json_path(
            "result.structuredContent.contracts_not_included",
            json!(["Contrato de Prestação de Serviços"]),
        )
        .assert_json_path("result.structuredContent.warning", json!(null));

    let logged = last_call().await?;
    assert_eq!(
        (logged.status, logged.patient_id),
        (McpCallStatus::Ok, Some(patient.id))
    );

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn asking_again_gives_the_same_links(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    links(&app, &token, about(&patient)).await;
    let first = SigningLinkIssuance::query().first_or_fail().await?;

    app.travel_to("2026-09-18T13:00:00Z".parse::<Timestamp>()?);
    links(&app, &token, about(&patient))
        .await
        .assert_json_path("result.structuredContent.links.0.url", first.signed_url()?)
        .assert_json_path("result.structuredContent.links.0.valid_until", "2026-09-23 10:00");
    assert_eq!(SigningLinkIssuance::query().count().await?, 2);

    app.travel_to("2026-09-24T13:00:00Z".parse::<Timestamp>()?);
    links(&app, &token, about(&patient))
        .await
        .assert_json_path("result.structuredContent.links.0.valid_until", "2026-10-01 10:00");
    assert_eq!(SigningLinkIssuance::query().count().await?, 4);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn one_procedure_can_be_asked_for(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let consented = ProcedureCategory::BotulinumToxin;
    let toxin = create!(Procedure::factory() { patient: &patient, category: consented }).await?;
    create!(Procedure::factory() { patient: &patient, category: consented }).await?;
    let foreign = create!(Procedure::factory() { category: consented }).await?;

    let mut arguments = about(&patient);
    arguments["procedure_id"] = json!(foreign.id);
    refused_with(&links(&app, &token, arguments.clone()).await, "no_consent_term").await?;

    arguments["procedure_id"] = json!(toxin.id);
    links(&app, &token, arguments)
        .await
        .assert_json_count_at("result.structuredContent.links", 3)
        .assert_json_path("result.structuredContent.links.2.procedure.procedure_id", toxin.id);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn no_link_is_given_while_the_patient_cannot_be_challenged(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    refused_with(&links(&app, &token, about(&patient)).await, "missing_data_for_links").await?;

    for kind in PatientAgreementType::CLINICAL {
        create!(PatientAgreement::factory() { patient: &patient, kind: kind, signed_at: laravel::now() }).await?;
    }

    links(&app, &token, about(&patient))
        .await
        .assert_json_path("result.structuredContent.links", json!([]));

    Ok(())
}

#[laravel::test(app = relaxed_app)]
async fn a_clinic_that_allows_it_is_warned_about_missing_data(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    links(&app, &token, about(&patient))
        .await
        .assert_json_count_at("result.structuredContent.links", 2)
        .assert_json_path(
            "result.structuredContent.warning",
            app::support::signing_links::INCOMPLETE_CADASTRO_NOTICE,
        );

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn links_out_of_reach_are_refused(app: Application) -> laravel::Result<()> {
    let (user, token) = professional(&app).await?;
    let (_, read_only) = McpToken::issue(&user, "Leitura", vec![McpScope::Read]).await?;
    let own = create!(Patient::factory().challengeable() { user: &user, name: "Camila Souza" }).await?;
    let foreign = Patient::factory().challengeable().create().await?;
    let archived = create!(Patient::factory().challengeable().archived() { user: &user }).await?;

    for patient in [&foreign, &archived] {
        refused_with(&links(&app, &token, about(patient)).await, "patient_not_found").await?;
    }

    refused_with(&links(&app, &read_only, about(&own)).await, "missing_scope").await?;
    refused_with(
        &links(
            &app,
            &token,
            json!({ "patient_id": own.id, "patient_name": "Beatriz Nunes" }),
        )
        .await,
        "patient_mismatch",
    )
    .await
}
