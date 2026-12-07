use app::http::handlers::public_signing::{answers, identity, signature};
use app::models::{
    Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureAgreement, ProcedureCategory,
    ProfessionalCouncil, SignatureEvent, SignerRole, SigningChannel, SigningLinkIssuance, User,
};
use app::support::pdf::PdfRenderer;
use app::support::signatures::content_hash;
use app::support::signatures::evidence::Signable;
use app::support::signing_links::{self, Origin};
use app::support::storage::DOCUMENTS;
use laravel::model::create;
use laravel::routing::RouteHandler;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

const SIGNATURE: &str = "data:image/png;base64,YXNzaW5hdHVyYQ==";

/// The questions the questionnaire may not leave unanswered.
const MANDATORY: [&str; 15] = [
    "queixa_principal",
    "em_tratamento_medico",
    "bom_estado_saude",
    "usa_medicamento",
    "tomou_anestesico",
    "tem_alergia",
    "sangra_muito",
    "dor_no_peito",
    "fez_cirurgia",
    "usa_marcapasso",
    "sinusite",
    "dor_cabeca_mandibula",
    "dificuldade_abrir_boca",
    "gravida_amamentando",
    "exames_complementares",
];

async fn professional() -> laravel::Result<User> {
    create!(User::factory() {
        name: "Dra. Emily Souza",
        council: ProfessionalCouncil::Cro,
        council_registration: "MG-069427",
    })
    .await
}

async fn challengeable() -> laravel::Result<Patient> {
    create!(Patient::factory().challengeable() { user: professional().await? }).await
}

async fn procedure_for(patient: &Patient, category: ProcedureCategory) -> laravel::Result<Procedure> {
    create!(Procedure::factory() { patient: patient, category: category }).await
}

/// The service contract as the clinic prepares it for a link.
async fn prepared_contract(patient: &Patient) -> laravel::Result<PatientAgreement> {
    create!(PatientAgreement::factory() {
        patient_id: patient.id,
        kind: PatientAgreementType::ContratoPrestacaoServicos,
        version: 1,
        form_data: json!({
            "procedimentos": "Toxina botulínica",
            "num_sessoes": "1",
            "valor_total": "1.200,00",
            "forma_pagamento": "3x no cartão",
        }),
    })
    .await
}

/// A link to one document, as the clinic would send it.
struct Link {
    document_type: &'static str,
    model_id: i64,
    url: String,
}

impl Link {
    fn to(document_type: &'static str, model_id: i64) -> laravel::Result<Self> {
        let expires = Timestamp::from_second(laravel::now().timestamp().as_second())?.plus(7.days());

        Ok(Self {
            document_type,
            model_id,
            url: signing_links::signed_url(document_type, model_id, expires)?,
        })
    }

    /// The link with its issuance on record, as the share buttons issue it.
    async fn issued(document_type: &'static str, model_id: i64, patient: &Patient) -> laravel::Result<(Self, i64)> {
        let issuer = User::find_or_fail(patient.user_id.expect("an owner")).await?;
        let origin = Origin {
            ip_address: "203.0.113.10".to_owned(),
            user_agent: Some("Mozilla/5.0".to_owned()),
        };
        let (issuance, url) = signing_links::issue(&issuer, patient, document_type, model_id, &origin).await?;

        Ok((
            Self {
                document_type,
                model_id,
                url,
            },
            issuance.id,
        ))
    }

    /// The endpoint a step posts to, as the page hands it over.
    fn step<H, T>(&self, handler: H) -> laravel::Result<String>
    where
        H: RouteHandler<T>,
    {
        let expires: i64 = self
            .url
            .split("expires=")
            .nth(1)
            .and_then(|rest| rest.split('&').next())
            .and_then(|expires| expires.parse().ok())
            .expect("an expiring link");

        laravel::url::temporary_signed_route(
            handler,
            Timestamp::from_second(expires)?,
            vec![
                ("document_type", self.document_type.to_owned()),
                ("model_id", self.model_id.to_string()),
                ("link", signing_links::fingerprint(&self.url)),
            ],
        )
    }
}

fn fields(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(field, value)| ((*field).to_owned(), (*value).to_owned()))
        .collect()
}

fn proving(patient: &Patient) -> Vec<(String, String)> {
    vec![
        ("challenge_cpf".to_owned(), patient.cpf.clone().expect("a cpf")),
        (
            "challenge_birth_date".to_owned(),
            patient.birth_date.expect("a birth date").to_string(),
        ),
    ]
}

fn signed() -> Vec<(String, String)> {
    fields(&[("signature_data", SIGNATURE), ("accepted_electronic_terms", "1")])
}

/// Every mandatory question answered "no", with the complaint and any
/// overrides.
fn questionnaire(extra: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut answers: Vec<(String, String)> = MANDATORY
        .iter()
        .skip(1)
        .map(|field| ((*field).to_owned(), "0".to_owned()))
        .collect();
    answers.push(("queixa_principal".to_owned(), "Rugas na testa".to_owned()));

    for (field, value) in extra {
        answers.retain(|(existing, _)| existing != field);
        answers.push(((*field).to_owned(), (*value).to_owned()));
    }

    answers
}

/// Posts a step the way the page does, carrying the session along and
/// landing back on the link.
async fn submit(
    app: &Application,
    page: &TestResponse,
    link: &Link,
    url: String,
    form: Vec<(String, String)>,
) -> TestResponse {
    app.post(url)
        .from(&link.url)
        .with_cookies_from(page)
        .form(form)
        .follow_redirects()
        .await
}

/// Opens the link and proves the patient's identity against the cadastro.
async fn identified(app: &Application, patient: &Patient, link: &Link) -> laravel::Result<TestResponse> {
    let page = app.get(&link.url).await;

    Ok(submit(app, &page, link, link.step(identity::store)?, proving(patient)).await)
}

async fn only_event() -> laravel::Result<SignatureEvent> {
    let [event] = <[SignatureEvent; 1]>::try_from(SignatureEvent::query().get().await?).expect("one event");

    Ok(event)
}

// ── Anamnese ─────────────────────────────────────────────────────────────────

#[laravel::test]
async fn the_identity_step_precedes_the_anamnese_questionnaire(app: Application) -> laravel::Result<()> {
    let patient = create!(Patient::factory() { user: professional().await? }).await?;
    let link = Link::to("anamnese", patient.id)?;

    let page = app.get(&link.url).await;
    page.assert_inertia()
        .component("signatures/Sign")
        .equals("step", "identity")
        .equals("document.type", "anamnese");

    let mut declared = fields(&[
        ("patient_cpf", "529.982.247-25"),
        ("patient_birth_date", "1990-05-17"),
        ("cep", "01001-000"),
        ("logradouro", "Rua das Flores"),
        ("numero", "123"),
        ("bairro", "Centro"),
        ("cidade", "São Paulo"),
    ]);
    declared.push(("uf".to_owned(), "SP".to_owned()));

    submit(&app, &page, &link, link.step(identity::store)?, declared)
        .await
        .assert_inertia()
        .equals("step", "form")
        .equals("errors", json!({}))
        .has_count("diseases", 10);

    Ok(())
}

#[laravel::test]
async fn the_questionnaire_must_be_answered_before_the_signature(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let link = Link::to("anamnese", patient.id)?;
    let page = identified(&app, &patient, &link).await?;

    let page = submit(&app, &page, &link, link.step(answers::store)?, Vec::new()).await;

    let page = page.assert_inertia();
    page.equals("step", "form");
    for field in MANDATORY {
        page.has(&format!("errors.{field}"));
    }

    app.post(link.step(signature::store)?)
        .from(&link.url)
        .with_cookies_from(&identified(&app, &patient, &link).await?)
        .form(signed())
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_patient_answers_and_signs_the_anamnese_through_a_link(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = challengeable().await?;
    let link = Link::to("anamnese", patient.id)?;
    let page = identified(&app, &patient, &link).await?;

    let page = submit(
        &app,
        &page,
        &link,
        link.step(answers::store)?,
        questionnaire(&[
            ("tem_alergia", "1"),
            ("qual_alergia", "Dipirona"),
            ("doencas[0]", "Diabetes"),
            ("doencas[1]", "Inexistente"),
        ]),
    )
    .await;

    page.assert_inertia()
        .equals("step", "signature")
        .equals("document.title", "Assinar Anamnese")
        .equals("answers.qual_alergia", "Dipirona")
        .satisfies("preview", |html: String| {
            html.contains("Rugas na testa") && html.contains("Dipirona")
        });

    submit(&app, &page, &link, link.step(signature::store)?, signed())
        .await
        .assert_inertia()
        .equals("step", "complete");

    let agreement = PatientAgreement::current(&patient, PatientAgreementType::Anamnese)
        .await?
        .expect("the signed anamnese");
    let form_data = agreement.form_data.clone().expect("the answers");

    assert!(agreement.is_signed());
    assert_eq!(form_data["queixa_principal"], json!("Rugas na testa"));
    assert_eq!(form_data["tem_alergia"], json!(true));
    assert_eq!(form_data["qual_medicamento"], json!(""));
    assert_eq!(form_data["doencas"]["Diabetes"], json!(true));
    assert_eq!(form_data["doencas"]["Hepatite"], json!(false));
    assert_eq!(form_data["doencas"].as_object().map(|doencas| doencas.len()), Some(10));

    let event = only_event().await?;
    assert_eq!(event.document_type, "anamnese");
    assert_eq!(event.signing_channel, SigningChannel::PublicLink);
    assert_eq!(event.signer_role, SignerRole::Patient);
    assert!(event.is_advanced());

    Ok(())
}

#[laravel::test]
async fn going_back_from_the_signature_replaces_the_answers(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let link = Link::to("anamnese", patient.id)?;
    let page = identified(&app, &patient, &link).await?;

    let page = submit(&app, &page, &link, link.step(answers::store)?, questionnaire(&[])).await;
    page.assert_inertia().equals("step", "signature");

    submit(
        &app,
        &page,
        &link,
        link.step(answers::store)?,
        questionnaire(&[("queixa_principal", "Manchas no rosto")]),
    )
    .await
    .assert_inertia()
    .equals("step", "signature")
    .equals("answers.queixa_principal", "Manchas no rosto")
    .satisfies("preview", |html: String| {
        html.contains("Manchas no rosto") && !html.contains("Rugas na testa")
    });

    Ok(())
}

#[laravel::test]
async fn a_signed_anamnese_cannot_be_signed_again_through_a_link(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    create!(PatientAgreement::factory() {
        patient_id: patient.id,
        kind: PatientAgreementType::Anamnese,
        signed_at: laravel::now(),
    })
    .await?;

    app.get(Link::to("anamnese", patient.id)?.url)
        .await
        .assert_inertia()
        .equals("step", "already_signed")
        .equals("actions", Value::Null);

    Ok(())
}

// ── Procedure consent term ───────────────────────────────────────────────────

#[laravel::test]
async fn a_procedure_link_also_gates_on_the_patient_identity(app: Application) -> laravel::Result<()> {
    let patient = create!(Patient::factory() { user: professional().await? }).await?;
    let procedure = procedure_for(&patient, ProcedureCategory::BotulinumToxin).await?;

    app.get(Link::to("procedure", procedure.id)?.url)
        .await
        .assert_inertia()
        .equals("step", "identity")
        .equals("patient.name", patient.name.clone());

    Ok(())
}

#[laravel::test]
async fn the_procedure_term_goes_straight_to_the_signature_with_its_marking(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
        markers: json!([
            { "id": "a1", "type": "arrow", "x1": 10, "y1": 50, "x2": 90, "y2": 50, "color": "#4a90d9", "width": 5 },
            { "id": "b1", "type": "badge", "x": 50, "y": 50 },
        ]),
    })
    .await?;
    let link = Link::to("procedure", procedure.id)?;

    identified(&app, &patient, &link)
        .await?
        .assert_inertia()
        .equals("step", "signature")
        .equals("document.title", "Termo de Consentimento")
        .equals("document.subtitle", ProcedureCategory::BotulinumToxin.label())
        .satisfies("preview", |html: String| {
            html.contains("Marcação do Procedimento") && html.contains("aria-label=\"Marcação facial\"")
        });

    app.post(link.step(answers::store)?)
        .from(&link.url)
        .with_cookies_from(&identified(&app, &patient, &link).await?)
        .form(questionnaire(&[]))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn signing_a_procedure_term_through_a_link_records_the_evidence(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = challengeable().await?;
    let procedure = procedure_for(&patient, ProcedureCategory::LipsFilling).await?;
    let (link, issuance_id) = Link::issued("procedure", procedure.id, &patient).await?;

    let page = identified(&app, &patient, &link).await?;
    submit(&app, &page, &link, link.step(signature::store)?, signed())
        .await
        .assert_inertia()
        .equals("step", "complete")
        .has("downloadUrl");

    let [agreement] = <[ProcedureAgreement; 1]>::try_from(ProcedureAgreement::query().get().await?).expect("one term");
    assert_eq!(agreement.procedure_id, procedure.id);
    assert!(agreement.signed_at.is_some());

    let event = only_event().await?;
    assert_eq!(event.document_type, "procedure");
    assert_eq!(event.document_subtype.as_deref(), Some("lips_filling"));
    assert_eq!(event.signable_type, Signable::PROCEDURE_AGREEMENT);
    assert_eq!(event.signable_id, agreement.id);
    assert_eq!(event.signing_channel, SigningChannel::PublicLink);
    assert!(event.is_advanced());

    let issuance = SigningLinkIssuance::find_or_fail(issuance_id).await?;
    assert!(issuance.consumed_at.is_some());
    assert_eq!(issuance.signature_event_id, Some(event.id));

    app.get(&link.url)
        .await
        .assert_inertia()
        .equals("step", "already_signed");

    Ok(())
}

#[laravel::test]
async fn a_procedure_without_a_written_term_cannot_be_signed(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let procedure = procedure_for(&patient, ProcedureCategory::Other).await?;

    app.get(Link::to("procedure", procedure.id)?.url)
        .await
        .assert_not_found();

    Ok(())
}

// ── Prepared service contract ────────────────────────────────────────────────

#[laravel::test]
async fn the_service_contract_can_be_signed_through_a_link(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = challengeable().await?;
    let contract = prepared_contract(&patient).await?;
    let link = Link::to("contrato-prestacao-servicos", contract.id)?;

    let page = identified(&app, &patient, &link).await?;
    page.assert_inertia()
        .equals("step", "signature")
        .equals("document.title", "Contrato de Prestação de Serviços")
        .satisfies("preview", |html: String| {
            html.contains("Toxina botulínica") && html.contains("1.200,00")
        });

    submit(&app, &page, &link, link.step(signature::store)?, signed())
        .await
        .assert_inertia()
        .equals("step", "complete");

    let signed = PatientAgreement::find_or_fail(contract.id).await?;
    assert!(signed.is_signed());
    assert_eq!(signed.form_data, contract.form_data);
    assert_eq!(
        PatientAgreement::query()
            .filter(PatientAgreement::patient_id.eq(patient.id))
            .count()
            .await?,
        1
    );

    let event = only_event().await?;
    assert_eq!(event.document_type, "contrato_prestacao_servicos");
    assert_eq!(event.signer_role, SignerRole::Patient);
    assert_eq!(event.signable_id, contract.id);
    assert_eq!(
        event.signed_content_sha256,
        Some(content_hash::of(contract.form_data.as_ref().expect("the figures")))
    );
    assert!(event.is_advanced());

    Ok(())
}

#[laravel::test]
async fn a_prepared_contract_already_signed_refuses_a_second_signature(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = challengeable().await?;
    let contract = prepared_contract(&patient).await?;
    let link = Link::to("contrato-prestacao-servicos", contract.id)?;

    let page = identified(&app, &patient, &link).await?;
    submit(&app, &page, &link, link.step(signature::store)?, signed()).await;

    let page = app.get(&link.url).await;
    page.assert_inertia()
        .equals("step", "already_signed")
        .equals("actions", Value::Null);

    app.post(link.step(signature::store)?)
        .from(&link.url)
        .with_cookies_from(&page)
        .form(signed())
        .await
        .assert_forbidden();

    assert_eq!(SignatureEvent::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_contract_link_only_opens_a_service_contract(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let anamnese = create!(PatientAgreement::factory() {
        patient_id: patient.id,
        kind: PatientAgreementType::Anamnese,
    })
    .await?;

    app.get(Link::to("contrato-prestacao-servicos", anamnese.id)?.url)
        .await
        .assert_not_found();
    app.get(Link::to("contrato-prestacao-servicos", patient.id + 1000)?.url)
        .await
        .assert_not_found();

    Ok(())
}
