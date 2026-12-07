use app::models::{
    Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureAgreement, ProcedureCategory,
    SigningLinkIssuance, User,
};
use app::support::signing_links;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn relaxed_app() -> Application {
    app::testing::configure()
        .with_env("SIGNATURES_REQUIRE_CHALLENGE_DATA", "false")
        .create()
}

async fn professional_with_patient() -> laravel::Result<(User, Patient)> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() {
        user: &user,
        phone: "(31) 98765-4321",
    })
    .await?;

    Ok((user, patient))
}

async fn issuances() -> laravel::Result<Vec<SigningLinkIssuance>> {
    SigningLinkIssuance::query().get().await
}

async fn tap(app: &Application, user: &User, document_type: &str, model_id: i64) -> TestResponse {
    app.post("/documents/signing-links")
        .acting_as(user)
        .json(json!({ "document_type": document_type, "model_id": model_id }))
        .await
}

#[laravel::test]
async fn the_documents_centre_issues_a_link_and_reuses_it_on_the_next_tap(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;

    let first = tap(&app, &user, "anamnese", patient.id).await;
    first.assert_ok().assert_json_path("notice", Value::Null);

    let second = tap(&app, &user, "anamnese", patient.id).await;

    let [issuance] = <[SigningLinkIssuance; 1]>::try_from(issuances().await?).expect("one issuance");
    assert_eq!(first.json()["link"]["ulid"], issuance.ulid.to_string());
    assert_eq!(second.json()["link"]["ulid"], issuance.ulid.to_string());
    assert_eq!(issuance.patient_id, Some(patient.id));
    assert_eq!(issuance.issued_by_user_id, Some(user.id));

    Ok(())
}

#[laravel::test]
async fn the_documents_centre_finds_the_patient_from_a_procedure_or_a_prepaid_draft(
    app: Application,
) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
    })
    .await?;
    let draft = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
    })
    .await?;

    tap(&app, &user, "procedure", procedure.id).await.assert_ok();
    tap(&app, &user, "contrato-pagamento-antecipado", draft.id)
        .await
        .assert_ok();

    let issued: Vec<(Option<i64>, String, i64)> = issuances()
        .await?
        .into_iter()
        .map(|issuance| (issuance.patient_id, issuance.document_type, issuance.model_id))
        .collect();

    assert_eq!(
        issued,
        [
            (Some(patient.id), "procedure".to_owned(), procedure.id),
            (Some(patient.id), "contrato-pagamento-antecipado".to_owned(), draft.id),
        ]
    );

    Ok(())
}

#[laravel::test]
async fn the_documents_centre_answers_404_for_anything_not_the_professionals_to_share(
    app: Application,
) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    let foreign = Patient::factory().challengeable().create().await?;
    let archived = create!(Patient::factory().challengeable().archived() { user: &user }).await?;
    let foreign_procedure = create!(Procedure::factory() { patient: &foreign }).await?;
    let signed_contract = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
        signed_at: laravel::now().timestamp(),
    })
    .await?;
    let services_draft = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPrestacaoServicos,
    })
    .await?;

    for (document_type, model_id) in [
        ("anamnese", foreign.id),
        ("image-authorization", archived.id),
        ("procedure", foreign_procedure.id),
        ("contrato-pagamento-antecipado", signed_contract.id),
        // Only the four types the page itself renders.
        ("contrato-prestacao-servicos", services_draft.id),
        ("receita-medica", patient.id),
    ] {
        tap(&app, &user, document_type, model_id).await.assert_not_found();
    }

    assert!(issuances().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_signed_document_answers_no_link_from_the_documents_centre(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
        signed_at: laravel::now().timestamp(),
    })
    .await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    create!(ProcedureAgreement::factory() {
        procedure: &procedure,
        signed_at: laravel::now().timestamp(),
    })
    .await?;

    for (document_type, model_id) in [("anamnese", patient.id), ("procedure", procedure.id)] {
        tap(&app, &user, document_type, model_id)
            .await
            .assert_ok()
            .assert_json_path("link", Value::Null);
    }

    assert!(issuances().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn an_incomplete_cadastro_gets_no_link_from_the_documents_centre(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    tap(&app, &user, "anamnese", patient.id).await.assert_forbidden();

    assert!(issuances().await?.is_empty());

    Ok(())
}

#[laravel::test(app = relaxed_app)]
async fn a_relaxed_clinic_gets_its_link_with_a_warning(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    tap(&app, &user, "anamnese", patient.id)
        .await
        .assert_ok()
        .assert_json_path("notice", signing_links::INCOMPLETE_CADASTRO_NOTICE);

    assert_eq!(issuances().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn documents_rows_carry_the_live_issuance_but_never_the_url(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ImageAuthorization,
        signed_at: laravel::now().timestamp(),
    })
    .await?;
    let ulid = tap(&app, &user, "anamnese", patient.id).await.json()["link"]["ulid"].clone();

    let response = app.get("/documents").acting_as(&user).await;
    response
        .assert_ok()
        .assert_inertia()
        .equals("cards.0.canShareLinks", true)
        .equals("cards.0.patientPhone", "(31) 98765-4321")
        .equals("cards.0.documents.0.key", "anamnese")
        .equals(
            "cards.0.documents.0.share",
            json!({
                "documentType": "anamnese",
                "modelId": patient.id,
                "label": "Anamnese",
                "issuance": ulid,
            }),
        )
        .equals("cards.0.documents.1.key", "image-authorization")
        .equals("cards.0.documents.1.share", Value::Null);

    assert!(!response.text().contains("/assinar/"));

    Ok(())
}

#[laravel::test]
async fn documents_cards_say_when_the_cadastro_cannot_support_a_link(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Patient::factory() { user: &user }).await?;

    app.get("/documents")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("cards.0.canShareLinks", false)
        .equals("cards.0.documents.0.share.issuance", Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_hub_offers_a_share_on_every_pending_document(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
    })
    .await?;
    let prepaid = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
    })
    .await?;
    let desistencia = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::DesistenciaInterrupcao,
    })
    .await?;
    let ulid = app
        .post(format!("/patients/{}/signing-links", patient.id))
        .acting_as(&user)
        .json(json!({ "document_type": "procedure", "model_id": procedure.id }))
        .await
        .json()["link"]["ulid"]
        .clone();

    app.get(format!("/patients/{}/agreements", patient.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("canShareLinks", true)
        .equals("patient.phone", "(31) 98765-4321")
        .equals("patientTerms.0.share.documentType", "anamnese")
        .equals("patientTerms.0.share.modelId", patient.id)
        .equals("patientTerms.0.share.issuance", Value::Null)
        .equals("procedures.0.share.issuance", ulid)
        .equals("procedures.0.share.label", "Termo de Consentimento — Toxina Botulínica")
        .equals("prepaidContracts.contracts.0.share.modelId", prepaid.id)
        // A clinic contract with nothing prepared is filled in, not shared.
        .equals("clinicContracts.0.share", Value::Null)
        .equals("clinicContracts.1.share.modelId", desistencia.id)
        .equals("clinicContracts.1.share.label", "Termo de Desistência / Interrupção");

    Ok(())
}

#[laravel::test]
async fn the_hub_says_once_when_the_cadastro_cannot_support_a_link(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.get(format!("/patients/{}/agreements", patient.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("canShareLinks", false);

    Ok(())
}
