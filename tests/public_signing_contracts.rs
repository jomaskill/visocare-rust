use app::http::handlers::public_signing::{identity, signature};
use app::models::{
    IdentityChallengeOutcome, Patient, PatientAgreement, PatientAgreementType, PendingSignature, ProfessionalCouncil,
    SignatureEvent, SignerRole, SigningChannel, User,
};
use app::support::pdf::PdfRenderer;
use app::support::signatures::{content_hash, professional_terms};
use app::support::signing_links;
use app::support::storage::DOCUMENTS;
use laravel::model::{create, update};
use laravel::routing::RouteHandler;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

const SIGNATURE: &str = "data:image/png;base64,YXNzaW5hdHVyYQ==";
const PROFESSIONAL_SIGNATURE: &str = "data:image/png;base64,YXNzaW5hdHVyYS1kYS1wcm9maXNzaW9uYWw=";
const PREPAID: &str = "contrato-pagamento-antecipado";
const WITHDRAWAL: &str = "desistencia-interrupcao";

async fn professional() -> laravel::Result<User> {
    create!(User::factory() {
        name: "Dra. Emily Souza",
        cpf: "529.982.247-25",
        council: ProfessionalCouncil::Crm,
        council_registration: "MG-069427",
        signature_data: PROFESSIONAL_SIGNATURE,
        electronic_terms_accepted_at: laravel::now(),
        electronic_terms_version: professional_terms::CURRENT_VERSION,
    })
    .await
}

async fn challengeable(user: &User) -> laravel::Result<Patient> {
    create!(Patient::factory().challengeable() { user: user }).await
}

/// The withdrawal term as the clinic prepares it for a link.
async fn prepared_withdrawal(patient: &Patient) -> laravel::Result<PatientAgreement> {
    create!(PatientAgreement::factory() {
        patient_id: patient.id,
        kind: PatientAgreementType::DesistenciaInterrupcao,
        version: 1,
        form_data: json!({
            "tipo": "desistencia",
            "tratamento": "Preenchimento facial",
            "valor_devolucao": "500,00",
            "via_devolucao": "PIX",
        }),
    })
    .await
}

fn terms() -> Value {
    json!({
        "procedimento": "Toxina botulínica",
        "num_sessoes": "1 aplicação",
        "valor_total": "1.200,00",
        "parcelas": [
            { "vencimento": "2026-08-20", "valor": "400,00" },
            { "vencimento": "2026-09-10", "valor": "300,00" },
            { "vencimento": "2026-09-30", "valor": "200,00" },
            { "vencimento": "2026-10-10", "valor": "300,00" },
        ],
        "prazo_execucao": "30",
    })
}

/// Generates the prepaid contract at the clinic, which applies the
/// professional's signature to it.
async fn generated_contract(app: &Application, user: &User, patient: &Patient) -> laravel::Result<PatientAgreement> {
    app.post(format!("/patients/{}/agreements/{PREPAID}", patient.id))
        .acting_as(user)
        .header("user-agent", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)")
        .json(terms())
        .await
        .assert_redirect();

    let contract = PatientAgreement::query()
        .filter(PatientAgreement::patient_id.eq(patient.id))
        .filter(PatientAgreement::kind.eq(PatientAgreementType::ContratoPagamentoAntecipado))
        .order_by(PatientAgreement::id.desc())
        .first()
        .await?
        .expect("the generated contract");

    Ok(contract)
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
    vec![
        ("signature_data".to_owned(), SIGNATURE.to_owned()),
        ("accepted_electronic_terms".to_owned(), "1".to_owned()),
    ]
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

async fn events_by(role: SignerRole) -> laravel::Result<Vec<SignatureEvent>> {
    SignatureEvent::query()
        .filter(SignatureEvent::signer_role.eq(role))
        .get()
        .await
}

async fn sole_event_by(role: SignerRole) -> laravel::Result<SignatureEvent> {
    let [event] = <[SignatureEvent; 1]>::try_from(events_by(role).await?).expect("one event");

    Ok(event)
}

// ── Withdrawal / interruption term ───────────────────────────────────────────

#[laravel::test]
async fn the_withdrawal_term_can_be_signed_through_a_link(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = challengeable(&professional().await?).await?;
    let term = prepared_withdrawal(&patient).await?;
    let link = Link::to(WITHDRAWAL, term.id)?;

    app.get(&link.url).await.assert_inertia().equals("step", "identity");

    let page = identified(&app, &patient, &link).await?;
    page.assert_inertia()
        .equals("step", "signature")
        .equals("document.title", "Desistência / Interrupção de Tratamento")
        .satisfies("preview", |html: String| {
            html.contains("Preenchimento facial") && html.contains("500,00") && html.contains("PIX")
        });

    submit(&app, &page, &link, link.step(signature::store)?, signed())
        .await
        .assert_inertia()
        .equals("step", "complete");

    let signed = PatientAgreement::find_or_fail(term.id).await?;
    assert!(signed.is_signed());
    // The patient signs the figures the clinic entered, and cannot change them.
    assert_eq!(signed.form_data, term.form_data);
    assert_eq!(
        PatientAgreement::query()
            .filter(PatientAgreement::patient_id.eq(patient.id))
            .count()
            .await?,
        1
    );

    let event = sole_event_by(SignerRole::Patient).await?;
    assert_eq!(SignatureEvent::query().count().await?, 1);
    assert_eq!(event.document_type, "desistencia_interrupcao");
    assert_eq!(event.signable_id, term.id);
    assert_eq!(event.signing_channel, SigningChannel::PublicLink);
    assert_eq!(
        event.signed_content_sha256,
        Some(content_hash::of(term.form_data.as_ref().expect("the figures")))
    );
    assert!(event.is_advanced());

    Ok(())
}

#[laravel::test]
async fn a_signed_withdrawal_term_refuses_a_second_signature(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = challengeable(&professional().await?).await?;
    let term = prepared_withdrawal(&patient).await?;
    let link = Link::to(WITHDRAWAL, term.id)?;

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
async fn a_withdrawal_link_only_opens_a_withdrawal_term(app: Application) -> laravel::Result<()> {
    let patient = challengeable(&professional().await?).await?;
    let contract = create!(PatientAgreement::factory() {
        patient_id: patient.id,
        kind: PatientAgreementType::ContratoPrestacaoServicos,
    })
    .await?;

    app.get(Link::to(WITHDRAWAL, contract.id)?.url).await.assert_not_found();
    app.get(Link::to(WITHDRAWAL, contract.id + 1000)?.url)
        .await
        .assert_not_found();

    Ok(())
}

// ── Prepaid contract, co-signed by the professional ──────────────────────────

#[laravel::test]
async fn the_contract_link_gates_on_the_patient_identity_and_shows_the_contract(
    app: Application,
) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = challengeable(&user).await?;
    let contract = generated_contract(&app, &user, &patient).await?;
    let link = Link::to(PREPAID, contract.id)?;

    app.get(&link.url).await.assert_inertia().equals("step", "identity");

    identified(&app, &patient, &link)
        .await?
        .assert_inertia()
        .equals("step", "signature")
        .equals("document.title", "Contrato com Pagamento Antecipado")
        .equals("document.subtitle", "Leia todo o contrato antes de assinar")
        .satisfies("preview", |html: String| {
            html.contains("CRONOGRAMA DE PAGAMENTOS")
                && html.contains("20/08/2026")
                && html.contains("10/10/2026")
                && html.contains("inscrito(a) sob o registro profissional CRM MG-069427")
                // The image applied when the contract was generated.
                && html.contains(PROFESSIONAL_SIGNATURE)
        });

    Ok(())
}

#[laravel::test]
async fn the_patient_signs_the_contract_and_each_signer_keeps_their_own_evidence(
    app: Application,
) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = challengeable(&user).await?;

    // The clinic generates the contract on the 1st; the patient signs at home
    // on the 4th. Two acts, days apart, from different devices.
    app.travel_to("2026-09-01T13:00:00Z".parse::<Timestamp>()?);
    let contract = generated_contract(&app, &user, &patient).await?;
    let draft_path = contract.storage_path.clone().expect("the unsigned PDF");
    update!(PendingSignature::query() {
        ip_address: Some("203.0.113.10".to_owned()),
    })
    .await?;

    app.travel_to("2026-09-04T18:45:00Z".parse::<Timestamp>()?);
    let link = Link::to(PREPAID, contract.id)?;
    let page = identified(&app, &patient, &link).await?;

    let done = submit(&app, &page, &link, link.step(signature::store)?, signed()).await;

    let signed = PatientAgreement::find_or_fail(contract.id).await?;
    assert!(signed.is_signed());
    assert!(signed.document_sha256.is_some());
    // The clinic's figures survive the patient's signature untouched.
    assert_eq!(signed.form_data, contract.form_data);

    let patient_event = sole_event_by(SignerRole::Patient).await?;
    let professional_event = sole_event_by(SignerRole::Professional).await?;

    done.assert_inertia()
        .equals("step", "complete")
        .satisfies("downloadUrl", |url: String| {
            url.contains(&patient_event.ulid.to_string()) && !url.contains(&professional_event.ulid.to_string())
        });

    assert_eq!(patient_event.signed_at, "2026-09-04T18:45:00Z".parse::<Timestamp>()?);
    assert_eq!(
        professional_event.signed_at,
        "2026-09-01T13:00:00Z".parse::<Timestamp>()?
    );
    // One document, two independently evidenced signatures.
    assert_eq!(professional_event.document_sha256, patient_event.document_sha256);
    assert_ne!(professional_event.verification_code, patient_event.verification_code);

    // Not described as a link signature by the patient...
    assert_eq!(patient_event.signing_channel, SigningChannel::PublicLink);
    assert_eq!(professional_event.signing_channel, SigningChannel::AuthenticatedSession);
    assert_eq!(
        professional_event.identity_challenge,
        IdentityChallengeOutcome::AuthenticatedUser
    );
    assert_eq!(professional_event.operator_user_id, Some(user.id));
    assert_eq!(professional_event.signer_cpf.as_deref(), Some("529.982.247-25"));
    assert_eq!(professional_event.signer_registry.as_deref(), Some("MG-069427"));

    // ...accepted on their own account, from their own address.
    assert_eq!(
        professional_event.accepted_terms_key.as_deref(),
        Some(professional_terms::KEY)
    );
    assert!(professional_event.signer_standing_terms_accepted_at.is_some());
    assert!(professional_event.is_advanced());
    assert_eq!(professional_event.ip_address.as_deref(), Some("203.0.113.10"));
    assert!(
        professional_event
            .user_agent
            .as_deref()
            .is_some_and(|agent| agent.contains("Macintosh"))
    );
    assert_ne!(professional_event.ip_address, patient_event.ip_address);

    // The pending signature is consumed once it becomes evidence.
    let pending = PendingSignature::query().first().await?.expect("the pending signature");
    assert!(pending.consumed_at.is_some());
    assert_eq!(pending.signature_event_id, Some(professional_event.id));

    // The unsigned PDF is replaced by the signed one, not left behind.
    documents
        .assert_exists(signed.storage_path.as_deref().expect("the signed PDF"))
        .await;
    documents.assert_missing(&draft_path).await;

    Ok(())
}

#[laravel::test]
async fn a_contract_the_professional_never_signed_cannot_be_signed_by_the_patient(
    app: Application,
) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = challengeable(&professional().await?).await?;
    let contract = create!(PatientAgreement::factory() {
        patient_id: patient.id,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
        form_data: terms(),
    })
    .await?;
    let link = Link::to(PREPAID, contract.id)?;

    let page = app.get(&link.url).await;
    page.assert_inertia()
        .equals("step", "professional_signature_missing")
        .equals("actions", Value::Null);

    // Nothing is asked of the patient, and nothing they send is signed.
    app.post(link.step(identity::store)?)
        .from(&link.url)
        .with_cookies_from(&page)
        .form(proving(&patient))
        .await
        .assert_forbidden();

    submit(&app, &page, &link, link.step(signature::store)?, signed())
        .await
        .assert_inertia()
        .equals("step", "professional_signature_missing");

    assert_eq!(SignatureEvent::query().count().await?, 0);
    assert!(!PatientAgreement::find_or_fail(contract.id).await?.is_signed());

    Ok(())
}

#[laravel::test]
async fn a_professional_signature_withdrawn_after_the_identity_step_stops_the_signature(
    app: Application,
) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = challengeable(&user).await?;
    let contract = generated_contract(&app, &user, &patient).await?;
    let link = Link::to(PREPAID, contract.id)?;

    let page = identified(&app, &patient, &link).await?;
    page.assert_inertia().equals("step", "signature");

    PendingSignature::query().delete().await?;

    submit(&app, &page, &link, link.step(signature::store)?, signed())
        .await
        .assert_inertia()
        .equals("step", "professional_signature_missing");

    assert_eq!(SignatureEvent::query().count().await?, 0);
    assert!(!PatientAgreement::find_or_fail(contract.id).await?.is_signed());

    Ok(())
}

#[laravel::test]
async fn a_professional_signature_over_other_figures_never_reaches_the_contract(
    app: Application,
) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = challengeable(&user).await?;
    let contract = generated_contract(&app, &user, &patient).await?;
    let link = Link::to(PREPAID, contract.id)?;

    update!(PendingSignature::query() {
        content_sha256: content_hash::of(&json!({ "valor_total": "900,00" })),
    })
    .await?;

    let page = identified(&app, &patient, &link).await?;

    app.post(link.step(signature::store)?)
        .from(&link.url)
        .with_cookies_from(&page)
        .form(signed())
        .await
        .assert_invalid_messages(&[(
            "signature_data",
            "O contrato foi alterado depois que o profissional o assinou. Peça à clínica que gere o contrato novamente e envie um novo link.",
        )]);

    assert_eq!(SignatureEvent::query().count().await?, 0);
    assert!(!PatientAgreement::find_or_fail(contract.id).await?.is_signed());
    let pending = PendingSignature::query().first().await?.expect("the pending signature");
    assert_eq!(pending.consumed_at, None);

    Ok(())
}

#[laravel::test]
async fn a_signed_contract_cannot_be_signed_again_through_the_link(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = challengeable(&user).await?;
    let contract = generated_contract(&app, &user, &patient).await?;
    let link = Link::to(PREPAID, contract.id)?;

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

    assert_eq!(events_by(SignerRole::Patient).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_contract_link_stops_working_once_the_contract_is_deleted(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = challengeable(&user).await?;
    let contract = generated_contract(&app, &user, &patient).await?;
    let link = Link::to(PREPAID, contract.id)?;

    app.delete(format!("/patients/{}/agreements/{PREPAID}/{}", patient.id, contract.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.get(&link.url).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_prepaid_link_only_opens_a_prepaid_contract(app: Application) -> laravel::Result<()> {
    let patient = challengeable(&professional().await?).await?;
    let withdrawal = prepared_withdrawal(&patient).await?;

    app.get(Link::to(PREPAID, withdrawal.id)?.url).await.assert_not_found();

    Ok(())
}
