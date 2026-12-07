use app::http::handlers::public_signing::{answers, guardian, identity, signature};
use app::models::{
    GuardianRelationship, IdentityChallengeOutcome, Patient, PatientAgreement, PatientAgreementType,
    ProfessionalCouncil, SignatureEvent, SignerRole, SigningChannel, SigningLinkIssuance, User,
};
use app::support::pdf::PdfRenderer;
use app::support::signatures::electronic_means_terms;
use app::support::signing_links::{self, Origin};
use app::support::storage::DOCUMENTS;
use laravel::model::create;
use laravel::routing::RouteHandler;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::Value;

const SIGNATURE: &str = "data:image/png;base64,YXNzaW5hdHVyYQ==";
const OTHER_CPF: &str = "111.444.777-35";

fn blocking_minors() -> Application {
    app::testing::configure()
        .with_env("SIGNATURES_MINORS_MODE", "block")
        .create()
}

fn requiring_issuance() -> Application {
    app::testing::configure()
        .with_env("SIGNATURES_REQUIRE_LINK_ISSUANCE", "true")
        .create()
}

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

async fn minor() -> laravel::Result<Patient> {
    create!(Patient::factory().challengeable() {
        user: professional().await?,
        birth_date: civil::date(2015, 3, 10),
    })
    .await
}

fn expiry() -> laravel::Result<Timestamp> {
    Ok(Timestamp::from_second(laravel::now().timestamp().as_second())?.plus(7.days()))
}

/// The link the clinic would send, signed as both apps sign it.
fn link_to(document_type: &str, model_id: i64) -> laravel::Result<String> {
    signing_links::signed_url(document_type, model_id, expiry()?)
}

fn link_of(patient: &Patient) -> laravel::Result<String> {
    link_to("image-authorization", patient.id)
}

/// A link with its issuance on record, as the share buttons issue it.
async fn issued_link(patient: &Patient) -> laravel::Result<(SigningLinkIssuance, String)> {
    let issuer = User::find_or_fail(patient.user_id.expect("an owner")).await?;
    let origin = Origin {
        ip_address: "203.0.113.10".to_owned(),
        user_agent: Some("Mozilla/5.0".to_owned()),
    };

    signing_links::issue(&issuer, patient, "image-authorization", patient.id, &origin).await
}

/// The endpoint a step posts to, as the page hands it over.
fn step_url<H, T>(handler: H, patient: &Patient, link: &str) -> laravel::Result<String>
where
    H: RouteHandler<T>,
{
    let expires: i64 = link
        .split("expires=")
        .nth(1)
        .and_then(|rest| rest.split('&').next())
        .and_then(|expires| expires.parse().ok())
        .expect("an expiring link");

    laravel::url::temporary_signed_route(
        handler,
        Timestamp::from_second(expires)?,
        vec![
            ("document_type", "image-authorization".to_owned()),
            ("model_id", patient.id.to_string()),
            ("link", signing_links::fingerprint(link)),
        ],
    )
}

fn proving(patient: &Patient) -> Vec<(&'static str, String)> {
    vec![
        ("challenge_cpf", patient.cpf.clone().expect("a cpf")),
        (
            "challenge_birth_date",
            patient.birth_date.expect("a birth date").to_string(),
        ),
    ]
}

fn declared_address() -> Vec<(&'static str, String)> {
    [
        ("cep", "01001-000"),
        ("logradouro", "Rua das Flores"),
        ("numero", "123"),
        ("complemento", "Apto 4"),
        ("bairro", "Centro"),
        ("cidade", "São Paulo"),
        ("uf", "SP"),
    ]
    .map(|(field, value)| (field, value.to_owned()))
    .to_vec()
}

fn fields(pairs: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    pairs
        .iter()
        .map(|(field, value)| (*field, (*value).to_owned()))
        .collect()
}

fn signed() -> Vec<(&'static str, String)> {
    fields(&[("signature_data", SIGNATURE), ("accepted_electronic_terms", "1")])
}

/// Posts a step the way the page does, carrying the session along and
/// landing back on the link.
async fn submit(
    app: &Application,
    page: &TestResponse,
    link: &str,
    url: String,
    form: Vec<(&'static str, String)>,
) -> TestResponse {
    app.post(url)
        .from(link)
        .with_cookies_from(page)
        .form(form)
        .follow_redirects()
        .await
}

/// Opens the link and proves the patient's identity against the cadastro.
async fn identified(app: &Application, patient: &Patient, link: &str) -> laravel::Result<TestResponse> {
    let page = app.get(link).await;
    let page = submit(
        app,
        &page,
        link,
        step_url(identity::store, patient, link)?,
        proving(patient),
    )
    .await;

    Ok(page)
}

/// Identity proved and every image use refused.
async fn at_signature(app: &Application, patient: &Patient, link: &str) -> laravel::Result<TestResponse> {
    let page = identified(app, patient, link).await?;

    Ok(submit(
        app,
        &page,
        link,
        step_url(answers::store, patient, link)?,
        fields(&[("identification", "sem_identificacao"), ("prazo_tipo", "revogacao")]),
    )
    .await)
}

async fn only_event() -> laravel::Result<SignatureEvent> {
    let [event] = <[SignatureEvent; 1]>::try_from(SignatureEvent::query().get().await?).expect("one event");

    Ok(event)
}

#[laravel::test]
async fn a_patient_with_incomplete_data_lands_on_the_identity_step(app: Application) -> laravel::Result<()> {
    let patient = create!(Patient::factory() { user: professional().await? }).await?;

    app.get(link_of(&patient)?)
        .await
        .assert_ok()
        .assert_see("noindex")
        .assert_inertia()
        .component("signatures/Sign")
        .equals("step", "identity")
        .equals("identity.mode", "declare")
        .equals("identity.challenged", json!([]))
        .equals("identity.declaresContractData", true)
        .equals("professional.name", "Dra. Emily Souza")
        .equals("professional.registration", "CRO MG-069427")
        .equals("downloadUrl", Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_patient_with_complete_data_must_still_confirm_their_identity(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let link = link_of(&patient)?;

    app.get(&link)
        .await
        .assert_inertia()
        .equals("step", "identity")
        .equals("identity.mode", "challenge")
        .equals("identity.challenged", json!(["cpf", "birth_date"]))
        .equals("actions.identity", step_url(identity::store, &patient, &link)?);

    Ok(())
}

#[laravel::test]
async fn a_patient_with_cpf_and_birth_date_on_file_must_confirm_both(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let link = link_of(&patient)?;

    identified(&app, &patient, &link)
        .await?
        .assert_inertia()
        .equals("step", "form")
        .equals("errors", json!({}));

    Ok(())
}

#[laravel::test]
async fn a_mismatched_cpf_is_rejected_without_revealing_which_field_failed(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let link = link_of(&patient)?;
    let page = app.get(&link).await;

    let mut answers = proving(&patient);
    answers[0].1 = OTHER_CPF.to_owned();

    app.post(step_url(identity::store, &patient, &link)?)
        .from(&link)
        .with_cookies_from(&page)
        .form(answers)
        .await
        .assert_invalid_messages(&[("challenge_cpf", "Os dados informados não conferem com o cadastro.")])
        .assert_valid(&["challenge_birth_date"]);

    Ok(())
}

#[laravel::test]
async fn a_mismatched_birth_date_is_rejected(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let link = link_of(&patient)?;
    let page = app.get(&link).await;

    let mut answers = proving(&patient);
    answers[1].1 = "1985-01-02".to_owned();

    let page = submit(&app, &page, &link, step_url(identity::store, &patient, &link)?, answers).await;

    page.assert_inertia()
        .equals("step", "identity")
        .has("errors.challenge_cpf");

    Ok(())
}

#[laravel::test]
async fn the_identity_step_persists_what_the_patient_fills_in(app: Application) -> laravel::Result<()> {
    let patient = create!(Patient::factory() { user: professional().await? }).await?;
    let link = link_of(&patient)?;
    let page = app.get(&link).await;

    let mut answers = declared_address();
    answers.push(("patient_cpf", "529.982.247-25".to_owned()));
    answers.push(("patient_birth_date", "1990-05-17".to_owned()));

    submit(&app, &page, &link, step_url(identity::store, &patient, &link)?, answers)
        .await
        .assert_inertia()
        .equals("step", "form");

    let patient = Patient::find_or_fail(patient.id).await?;

    // `complemento` is not a contract field, so a link never writes it.
    assert_eq!(
        patient.full_address().as_deref(),
        Some("Rua das Flores, 123 — Centro, São Paulo/SP, CEP 01001-000")
    );
    assert_eq!(patient.complemento, None);
    assert_eq!(patient.cpf.as_deref(), Some("529.982.247-25"));
    assert_eq!(patient.birth_date, Some(civil::date(1990, 5, 17)));

    Ok(())
}

#[laravel::test]
async fn a_patient_missing_only_the_birth_date_declares_it_and_has_the_cpf_challenged(
    app: Application,
) -> laravel::Result<()> {
    let patient = create!(Patient::factory().with_contract_data() { user: professional().await? }).await?;
    let link = link_of(&patient)?;
    let page = app.get(&link).await;

    page.assert_inertia().equals("identity.mode", "mixed");

    let page = submit(
        &app,
        &page,
        &link,
        step_url(identity::store, &patient, &link)?,
        fields(&[
            ("challenge_cpf", "529.982.247-25"),
            ("patient_birth_date", "1988-03-04"),
        ]),
    )
    .await;

    page.assert_inertia().equals("step", "form");
    assert_eq!(
        Patient::find_or_fail(patient.id).await?.birth_date,
        Some(civil::date(1988, 3, 4))
    );

    Ok(())
}

#[laravel::test]
async fn the_public_page_cannot_overwrite_identification_already_on_file(app: Application) -> laravel::Result<()> {
    let patient = create!(Patient::factory() {
        user: professional().await?,
        cpf: OTHER_CPF,
    })
    .await?;
    let link = link_of(&patient)?;
    let page = app.get(&link).await;

    let mut answers = declared_address();
    answers.push(("challenge_cpf", OTHER_CPF.to_owned()));
    answers.push(("patient_cpf", "529.982.247-25".to_owned()));
    answers.push(("patient_birth_date", "1990-05-17".to_owned()));

    submit(&app, &page, &link, step_url(identity::store, &patient, &link)?, answers)
        .await
        .assert_inertia()
        .equals("step", "form");

    let patient = Patient::find_or_fail(patient.id).await?;

    assert_eq!(patient.cpf.as_deref(), Some(OTHER_CPF));
    assert_eq!(patient.cidade.as_deref(), Some("São Paulo"));

    Ok(())
}

#[laravel::test]
async fn the_identity_step_requires_every_contract_field_except_complemento(app: Application) -> laravel::Result<()> {
    let patient = create!(Patient::factory() { user: professional().await? }).await?;
    let link = link_of(&patient)?;
    let page = app.get(&link).await;

    app.post(step_url(identity::store, &patient, &link)?)
        .from(&link)
        .with_cookies_from(&page)
        .form(Vec::<(&str, &str)>::new())
        .await
        .assert_invalid(&[
            "patient_cpf",
            "patient_birth_date",
            "cep",
            "logradouro",
            "numero",
            "bairro",
            "cidade",
            "uf",
        ])
        .assert_valid(&["complemento"]);

    Ok(())
}

#[laravel::test]
async fn repeated_failed_challenges_lock_that_link_but_not_another(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let link = link_of(&patient)?;
    let page = app.get(&link).await;

    let mut wrong = proving(&patient);
    wrong[0].1 = OTHER_CPF.to_owned();

    for _ in 0..5 {
        submit(
            &app,
            &page,
            &link,
            step_url(identity::store, &patient, &link)?,
            wrong.clone(),
        )
        .await;
    }

    submit(
        &app,
        &page,
        &link,
        step_url(identity::store, &patient, &link)?,
        proving(&patient),
    )
    .await
    .assert_inertia()
    .equals("step", "identity")
    .satisfies("errors.challenge_cpf", |message: String| {
        message.starts_with("Muitas tentativas")
    });

    // A second link to the same patient has a limiter of its own.
    app.travel(1.second());
    let other = link_of(&patient)?;
    assert_ne!(other, link);

    identified(&app, &patient, &other)
        .await?
        .assert_inertia()
        .equals("step", "form");

    Ok(())
}

#[laravel::test]
async fn the_image_authorization_asks_its_questions_before_the_signature(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = challengeable().await?;
    let link = link_of(&patient)?;

    let page = identified(&app, &patient, &link).await?;
    page.assert_inertia().equals("preview", Value::Null);

    let page = submit(
        &app,
        &page,
        &link,
        step_url(answers::store, &patient, &link)?,
        fields(&[
            ("allows_ensino", "1"),
            ("identification", "sem_identificacao"),
            ("prazo_tipo", "revogacao"),
        ]),
    )
    .await;

    page.assert_inertia()
        .equals("step", "signature")
        .satisfies("preview", |preview: String| !preview.is_empty());

    submit(
        &app,
        &page,
        &link,
        step_url(signature::store, &patient, &link)?,
        signed(),
    )
    .await;

    let stored = PatientAgreement::current(&patient, PatientAgreementType::ImageAuthorization)
        .await?
        .expect("a signed authorization");

    assert!(stored.is_signed());
    assert_eq!(
        stored.form_data,
        Some(json!({
            "finalidades": { "divulgacao": false, "ensino": true },
            "identificacao": "sem_identificacao",
            "prazo": { "tipo": "revogacao", "anos": null },
        }))
    );

    Ok(())
}

#[laravel::test]
async fn the_signer_leaves_with_a_short_lived_link_to_the_archived_pdf(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = challengeable().await?;
    let (issuance, link) = issued_link(&patient).await?;

    let page = at_signature(&app, &patient, &link).await?;
    page.assert_inertia().equals("downloadUrl", Value::Null);

    let page = submit(
        &app,
        &page,
        &link,
        step_url(signature::store, &patient, &link)?,
        signed(),
    )
    .await;
    let event = only_event().await?;

    page.assert_inertia()
        .equals("step", "complete")
        .equals("actions", Value::Null)
        .satisfies("downloadUrl", |url: String| {
            url.contains(&format!("/assinar/documentos/{}/baixar", event.ulid))
        });

    let issuance = SigningLinkIssuance::find_or_fail(issuance.id).await?;
    assert!(issuance.consumed_at.is_some());
    assert_eq!(issuance.signature_event_id, Some(event.id));
    assert_eq!(event.link_issuance_id, Some(issuance.id));

    // Opening the link again shows only that it was signed.
    app.get(&link)
        .await
        .assert_inertia()
        .equals("step", "already_signed")
        .equals("downloadUrl", Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_download_link_serves_the_document_just_signed(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = challengeable().await?;
    let link = link_of(&patient)?;

    let page = at_signature(&app, &patient, &link).await?;
    let page = submit(
        &app,
        &page,
        &link,
        step_url(signature::store, &patient, &link)?,
        signed(),
    )
    .await;

    let mut url = String::new();
    page.assert_inertia().satisfies("downloadUrl", |download: String| {
        url = download;
        true
    });

    app.get(url).await.assert_ok().assert_download("documento-assinado.pdf");

    Ok(())
}

#[laravel::test]
async fn a_public_signature_records_the_link_and_the_challenge(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = challengeable().await?;
    let link = link_of(&patient)?;

    let page = at_signature(&app, &patient, &link).await?;
    submit(
        &app,
        &page,
        &link,
        step_url(signature::store, &patient, &link)?,
        signed(),
    )
    .await;

    let event = only_event().await?;

    assert_eq!(event.signing_channel, SigningChannel::PublicLink);
    assert_eq!(event.link_fingerprint, Some(signing_links::fingerprint(&link)));
    assert!(event.link_expires_at.is_some());
    assert_eq!(event.operator_user_id, None);
    assert_eq!(event.identity_attested_by_user_id, None);
    assert_eq!(event.identity_challenge, IdentityChallengeOutcome::Verified);
    assert_eq!(
        event.identity_challenge_fields.clone().map(|fields| fields.0),
        Some(vec!["cpf".to_owned(), "birth_date".to_owned()])
    );
    assert_eq!(event.signer_role, SignerRole::Patient);
    assert_eq!(event.signer_name, patient.name);
    assert_eq!(event.document_type, "image_authorization");
    assert_eq!(
        event.accepted_terms_version.as_deref(),
        Some(electronic_means_terms::CURRENT_VERSION)
    );
    assert!(event.is_advanced());

    Ok(())
}

#[laravel::test]
async fn a_declared_identity_is_not_treated_as_an_advanced_signature(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = create!(Patient::factory() { user: professional().await? }).await?;
    let link = link_of(&patient)?;
    let page = app.get(&link).await;

    let mut answers = declared_address();
    answers.push(("patient_cpf", "529.982.247-25".to_owned()));
    answers.push(("patient_birth_date", "1990-05-17".to_owned()));

    let page = submit(&app, &page, &link, step_url(identity::store, &patient, &link)?, answers).await;
    let page = submit(
        &app,
        &page,
        &link,
        step_url(answers::store, &patient, &link)?,
        fields(&[("identification", "sem_identificacao"), ("prazo_tipo", "revogacao")]),
    )
    .await;
    submit(
        &app,
        &page,
        &link,
        step_url(signature::store, &patient, &link)?,
        signed(),
    )
    .await;

    let event = only_event().await?;

    assert_eq!(event.identity_challenge, IdentityChallengeOutcome::Declared);
    assert_eq!(event.signer_cpf.as_deref(), Some("529.982.247-25"));
    assert!(!event.is_advanced());

    Ok(())
}

#[laravel::test]
async fn nothing_can_be_signed_before_the_identity_step(app: Application) -> laravel::Result<()> {
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = challengeable().await?;
    let link = link_of(&patient)?;
    let page = app.get(&link).await;

    app.post(step_url(signature::store, &patient, &link)?)
        .from(&link)
        .with_cookies_from(&page)
        .form(signed())
        .await
        .assert_forbidden();

    app.post(step_url(answers::store, &patient, &link)?)
        .from(&link)
        .with_cookies_from(&page)
        .form(fields(&[
            ("identification", "sem_identificacao"),
            ("prazo_tipo", "revogacao"),
        ]))
        .await
        .assert_forbidden();

    assert_eq!(SignatureEvent::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_step_endpoint_only_answers_its_own_signature(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let link = link_of(&patient)?;
    let tampered = step_url(identity::store, &patient, &link)?.replace("link=", "link=0");

    app.post(tampered).form(proving(&patient)).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_link_signed_with_another_key_or_altered_is_refused(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let link = link_of(&patient)?;

    app.get(link.replace(&format!("/{}?", patient.id), "/999999?"))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_link_to_a_missing_document_is_not_found(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;

    app.get(link_to("contrato-pagamento-antecipado", patient.id)?)
        .await
        .assert_not_found();
    app.get(link_to("desistencia-interrupcao", patient.id)?)
        .await
        .assert_not_found();
    app.get(link_to("procedure", 999_999)?).await.assert_not_found();
    app.get(link_to("image-authorization", 999_999)?)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn an_archived_patient_cannot_be_signed_for(app: Application) -> laravel::Result<()> {
    let patient = create!(Patient::factory().challengeable().archived() { user: professional().await? }).await?;

    app.get(link_of(&patient)?).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn an_already_signed_document_cannot_be_signed_again(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    create!(PatientAgreement::factory() {
        patient_id: patient.id,
        kind: PatientAgreementType::ImageAuthorization,
        signed_at: laravel::now(),
    })
    .await?;

    app.get(link_of(&patient)?)
        .await
        .assert_inertia()
        .equals("step", "already_signed")
        .equals("actions", Value::Null)
        .equals("downloadUrl", Value::Null);

    Ok(())
}

#[laravel::test]
async fn opening_an_issued_link_is_recorded_once(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let (issuance, link) = issued_link(&patient).await?;

    app.get(&link).await.assert_ok();
    let opened = SigningLinkIssuance::find_or_fail(issuance.id)
        .await?
        .first_opened_at
        .expect("the first open");

    app.travel(1.hour());
    app.get(&link).await.assert_ok();

    assert_eq!(
        SigningLinkIssuance::find_or_fail(issuance.id).await?.first_opened_at,
        Some(opened)
    );

    Ok(())
}

#[laravel::test]
async fn a_revoked_link_stops_working_before_it_expires(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;
    let (mut issuance, link) = issued_link(&patient).await?;
    laravel::model::update!(issuance {
        revoked_at: Some(laravel::now().timestamp())
    })
    .await?;

    let page = app.get(&link).await;
    page.assert_inertia()
        .equals("step", "revoked")
        .equals("actions", Value::Null);

    app.post(step_url(identity::store, &patient, &link)?)
        .from(&link)
        .with_cookies_from(&page)
        .form(proving(&patient))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = requiring_issuance)]
async fn a_link_that_is_not_on_record_is_refused_when_issuance_is_required(app: Application) -> laravel::Result<()> {
    let patient = challengeable().await?;

    app.get(link_of(&patient)?).await.assert_not_found();

    let (_, link) = issued_link(&patient).await?;
    app.get(link).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_public_link_asks_the_guardian_to_identify_themselves(app: Application) -> laravel::Result<()> {
    let patient = minor().await?;
    let link = link_of(&patient)?;

    identified(&app, &patient, &link)
        .await?
        .assert_inertia()
        .equals("step", "guardian");

    Ok(())
}

#[laravel::test]
async fn a_guardian_on_file_is_challenged_rather_than_believed(app: Application) -> laravel::Result<()> {
    let patient = minor().await?;
    laravel::model::update!(Patient::query().filter(Patient::id.eq(patient.id)) {
        guardian_name: Some("Marina Souza".to_owned()),
        guardian_cpf: Some(OTHER_CPF.to_owned()),
        guardian_relationship: Some(GuardianRelationship::Mae),
    })
    .await?;
    let patient = Patient::find_or_fail(patient.id).await?;
    let link = link_of(&patient)?;
    let page = identified(&app, &patient, &link).await?;

    let guardian = |cpf: &str| {
        fields(&[
            ("guardian_name", "Marina Souza"),
            ("guardian_cpf", cpf),
            ("guardian_relationship", "mae"),
        ])
    };

    let page = submit(
        &app,
        &page,
        &link,
        step_url(guardian::store, &patient, &link)?,
        guardian("529.982.247-25"),
    )
    .await;
    page.assert_inertia()
        .equals("step", "guardian")
        .has("errors.guardian_cpf");

    submit(
        &app,
        &page,
        &link,
        step_url(guardian::store, &patient, &link)?,
        guardian(OTHER_CPF),
    )
    .await
    .assert_inertia()
    .equals("step", "form");

    Ok(())
}

#[laravel::test]
async fn a_guardian_the_clinic_never_met_is_recorded_as_declared(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let patient = minor().await?;
    let link = link_of(&patient)?;
    let page = identified(&app, &patient, &link).await?;

    let page = submit(
        &app,
        &page,
        &link,
        step_url(guardian::store, &patient, &link)?,
        fields(&[
            ("guardian_name", "Marina Souza"),
            ("guardian_cpf", OTHER_CPF),
            ("guardian_relationship", "mae"),
        ]),
    )
    .await;
    let page = submit(
        &app,
        &page,
        &link,
        step_url(answers::store, &patient, &link)?,
        fields(&[("identification", "sem_identificacao"), ("prazo_tipo", "revogacao")]),
    )
    .await;
    submit(
        &app,
        &page,
        &link,
        step_url(signature::store, &patient, &link)?,
        signed(),
    )
    .await;

    let event = only_event().await?;

    assert_eq!(event.identity_challenge, IdentityChallengeOutcome::Declared);
    assert_eq!(event.signer_role, SignerRole::LegalGuardian);
    assert_eq!(event.signer_name, "Marina Souza");
    assert_eq!(event.represented_name.as_deref(), Some(patient.name.as_str()));
    assert_eq!(event.guardian_relationship, Some(GuardianRelationship::Mae));
    assert!(!event.is_advanced());

    // Remembered, so the next link challenges the guardian instead.
    let patient = Patient::find_or_fail(patient.id).await?;
    assert_eq!(patient.guardian_cpf.as_deref(), Some(OTHER_CPF));
    assert_eq!(patient.guardian_relationship, Some(GuardianRelationship::Mae));

    Ok(())
}

#[laravel::test(app = blocking_minors)]
async fn a_clinic_can_refuse_remote_guardian_signatures_entirely(app: Application) -> laravel::Result<()> {
    let patient = minor().await?;
    let link = link_of(&patient)?;
    let page = identified(&app, &patient, &link).await?;

    page.assert_inertia()
        .equals("step", "blocked_minor")
        .equals("actions", Value::Null);

    app.post(step_url(signature::store, &patient, &link)?)
        .from(&link)
        .with_cookies_from(&page)
        .form(signed())
        .await
        .assert_forbidden();

    assert_eq!(SignatureEvent::query().count().await?, 0);

    Ok(())
}
