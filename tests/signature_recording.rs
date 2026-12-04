use app::models::{
    IdentityChallengeOutcome, Patient, PatientAgreement, ProcedureAgreement, ProfessionalCouncil, SignatureEvent,
    SignatureProvenance, SignerRole, SigningChannel, User,
};
use app::support::signatures::archiver::{self, Seal, SignedArchive};
use app::support::signatures::evidence::{self, Signable, SignatureRequest, UnknownTermsVersion};
use app::support::signatures::{self, TEMPLATE_VERSION, electronic_means_terms, professional_terms};
use app::support::storage::DOCUMENTS;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use sha2::{Digest, Sha256};

const SIGNATURE: &str = "data:image/png;base64,YXNzaW5hdHVyYQ==";

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

async fn archived(user: &User, patient: &Patient, pdf: &[u8]) -> laravel::Result<SignedArchive> {
    archiver::archive(
        Seal::new().await?,
        pdf,
        user,
        patient,
        "autorizacao_imagem",
        at("2026-09-07T22:30:15Z"),
    )
    .await
}

fn patient_signing<'a>(user: &'a User, patient: &'a Patient) -> SignatureRequest<'a> {
    let mut request = SignatureRequest::new(
        patient,
        user,
        "image_authorization",
        SIGNATURE,
        SignerRole::Patient,
        &patient.name,
        SigningChannel::InClinic,
    );
    request.signer_cpf = patient.cpf.clone();
    request.signer_birth_date = patient.birth_date;
    request.identity_outcome = IdentityChallengeOutcome::AttestedInPerson;
    request.operator_user_id = Some(user.id);
    request.identity_attested_by_user_id = Some(user.id);
    request.terms_key = Some(electronic_means_terms::KEY.to_owned());
    request.terms_version = Some(electronic_means_terms::CURRENT_VERSION.to_owned());
    request.ip_address = Some("203.0.113.7".to_owned());

    request
}

#[laravel::test]
async fn signing_records_the_signer_identity_snapshot(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let mut patient = create!(Patient::factory().challengeable() { user: &user, name: "Ana Costa" }).await?;
    let agreement = create!(PatientAgreement::factory() { patient: &patient }).await?;
    let archive = archived(&user, &patient, b"%PDF-1.4 autorizacao").await?;
    let signed_at = at("2026-09-07T22:30:15Z");

    let event = evidence::record(&patient_signing(&user, &patient), &archive, &agreement, signed_at, None).await?;

    update!(patient {
        name: "Ana Costa Silva",
        cpf: "111.444.777-35",
    })
    .await?;
    let event = SignatureEvent::find_or_fail(event.id).await?;

    assert_eq!(event.signer_name, "Ana Costa");
    assert_eq!(event.signer_cpf.as_deref(), Some("529.982.247-25"));
    assert_eq!(event.signer_birth_date, Some(civil::date(1990, 5, 17)));
    assert_eq!(event.signer_role, SignerRole::Patient);
    assert_eq!(event.document_type, "image_authorization");
    assert_eq!(event.document_version, TEMPLATE_VERSION);
    assert_eq!(event.patient_id, Some(patient.id));
    assert_eq!(event.user_id, Some(user.id));
    assert_eq!(event.signable_type, r"App\Models\PatientAgreement");
    assert_eq!(event.signable_id, agreement.id);
    assert_eq!(event.signed_at, signed_at);
    assert_eq!(event.provenance, SignatureProvenance::Live);

    Ok(())
}

#[laravel::test]
async fn signing_records_the_sha256_of_the_exact_archived_pdf(_app: Application) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let agreement = create!(PatientAgreement::factory() { patient: &patient }).await?;
    let archive = archived(&user, &patient, b"%PDF-1.4 autorizacao").await?;

    let event = evidence::record(
        &patient_signing(&user, &patient),
        &archive,
        &agreement,
        laravel::now().timestamp(),
        None,
    )
    .await?;

    let bytes = documents.get(&event.storage_path).await?;

    assert_eq!(hex::encode(Sha256::digest(&bytes)), event.document_sha256);
    assert_eq!(bytes.len(), event.document_byte_size as usize);
    assert_eq!(event.storage_disk, DOCUMENTS);
    assert_eq!(event.ulid, archive.ulid);
    assert_eq!(event.verification_code, archive.verification_code);
    assert!(archiver::verify(&event).await?);

    Ok(())
}

#[laravel::test]
async fn signing_records_the_accepted_terms_wording_and_version_verbatim(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let agreement = create!(PatientAgreement::factory() { patient: &patient }).await?;
    let archive = archived(&user, &patient, b"%PDF-1.4 autorizacao").await?;

    let event = evidence::record(
        &patient_signing(&user, &patient),
        &archive,
        &agreement,
        laravel::now().timestamp(),
        None,
    )
    .await?;

    assert_eq!(event.accepted_terms_key.as_deref(), Some(electronic_means_terms::KEY));
    assert_eq!(
        event.accepted_terms_version.as_deref(),
        Some(electronic_means_terms::CURRENT_VERSION)
    );
    assert_eq!(
        event.accepted_terms_text.as_deref(),
        Some(electronic_means_terms::CURRENT_TEXT)
    );
    assert_eq!(
        event.accepted_terms_hash,
        Some(signatures::hash(electronic_means_terms::CURRENT_TEXT))
    );

    Ok(())
}

#[laravel::test]
async fn an_earlier_terms_version_is_recorded_in_its_own_wording(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let agreement = create!(PatientAgreement::factory() { patient: &patient }).await?;
    let archive = archived(&user, &patient, b"%PDF-1.4 autorizacao").await?;
    let mut request = patient_signing(&user, &patient);
    request.terms_version = Some("2026-08-01".to_owned());

    let event = evidence::record(&request, &archive, &agreement, laravel::now().timestamp(), None).await?;

    assert_eq!(
        event.accepted_terms_hash.as_deref(),
        Some("3f9bb9757bee4d775728de3ece999daca981cdbb4cc2b863d3a418d723425996")
    );
    assert_ne!(
        event.accepted_terms_text.as_deref(),
        Some(electronic_means_terms::CURRENT_TEXT)
    );

    Ok(())
}

#[laravel::test]
async fn a_terms_version_never_on_offer_records_nothing(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let agreement = create!(PatientAgreement::factory() { patient: &patient }).await?;
    let archive = archived(&user, &patient, b"%PDF-1.4 autorizacao").await?;
    let mut request = patient_signing(&user, &patient);
    request.terms_version = Some("1999-01-01".to_owned());

    let error = evidence::record(&request, &archive, &agreement, laravel::now().timestamp(), None)
        .await
        .expect_err("an unknown wording cannot be recorded");

    assert!(error.is::<UnknownTermsVersion>());
    assert_eq!(SignatureEvent::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn signing_without_terms_stores_no_wording(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let agreement = create!(PatientAgreement::factory() { patient: &patient }).await?;
    let archive = archived(&user, &patient, b"%PDF-1.4 autorizacao").await?;
    let mut request = patient_signing(&user, &patient);
    request.terms_version = None;

    let event = evidence::record(&request, &archive, &agreement, laravel::now().timestamp(), None).await?;

    assert_eq!(event.accepted_terms_text, None);
    assert_eq!(event.accepted_terms_hash, None);
    assert!(!event.is_advanced());

    Ok(())
}

#[laravel::test]
async fn signing_records_the_operator_and_their_attestation_of_the_signer_identity(
    _app: Application,
) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let agreement = create!(PatientAgreement::factory() { patient: &patient }).await?;
    let archive = archived(&user, &patient, b"%PDF-1.4 autorizacao").await?;

    let event = evidence::record(
        &patient_signing(&user, &patient),
        &archive,
        &agreement,
        laravel::now().timestamp(),
        None,
    )
    .await?;

    assert_eq!(event.operator_user_id, Some(user.id));
    assert_eq!(event.signing_channel, SigningChannel::InClinic);
    assert_eq!(event.identity_challenge, IdentityChallengeOutcome::AttestedInPerson);
    assert_eq!(event.identity_attested_by_user_id, Some(user.id));
    assert_eq!(event.ip_address.as_deref(), Some("203.0.113.7"));
    assert!(event.is_advanced());

    Ok(())
}

#[laravel::test]
async fn signing_records_the_link_fingerprint_for_a_public_link_signature(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let agreement = create!(PatientAgreement::factory() { patient: &patient }).await?;
    let archive = archived(&user, &patient, b"%PDF-1.4 autorizacao").await?;
    let expires_at = at("2026-09-14T22:30:15Z");
    let mut request = patient_signing(&user, &patient);
    request.channel = SigningChannel::PublicLink;
    request.identity_outcome = IdentityChallengeOutcome::Verified;
    request.operator_user_id = None;
    request.identity_attested_by_user_id = None;
    request.link_fingerprint = Some(signatures::hash("link-assinado"));
    request.link_expires_at = Some(expires_at);
    request.challenged_fields = Some(vec!["cpf".to_owned(), "birth_date".to_owned()]);
    request.identity_attempts = 2;

    let event = evidence::record(&request, &archive, &agreement, laravel::now().timestamp(), None).await?;

    assert_eq!(event.signing_channel, SigningChannel::PublicLink);
    assert_eq!(event.link_fingerprint, Some(signatures::hash("link-assinado")));
    assert_eq!(event.link_expires_at, Some(expires_at));
    assert_eq!(event.operator_user_id, None);
    assert_eq!(event.identity_challenge, IdentityChallengeOutcome::Verified);
    assert_eq!(
        event.identity_challenge_fields.clone().map(|fields| fields.0),
        Some(vec!["cpf".to_owned(), "birth_date".to_owned()])
    );
    assert_eq!(event.identity_challenge_attempts, 2);
    assert!(event.is_advanced());

    Ok(())
}

#[laravel::test]
async fn a_declared_identity_is_not_treated_as_an_advanced_signature(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let agreement = create!(PatientAgreement::factory() { patient: &patient }).await?;
    let archive = archived(&user, &patient, b"%PDF-1.4 autorizacao").await?;
    let mut request = patient_signing(&user, &patient);
    request.channel = SigningChannel::PublicLink;
    request.identity_outcome = IdentityChallengeOutcome::Declared;

    let event = evidence::record(&request, &archive, &agreement, laravel::now().timestamp(), None).await?;

    assert_eq!(event.identity_challenge, IdentityChallengeOutcome::Declared);
    assert!(!event.is_advanced());

    Ok(())
}

#[laravel::test]
async fn the_signature_image_is_hashed_apart_from_the_pdf(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let agreement = create!(PatientAgreement::factory() { patient: &patient }).await?;
    let archive = archived(&user, &patient, b"%PDF-1.4 autorizacao").await?;
    let mut request = patient_signing(&user, &patient);
    request.user_agent = Some("a".repeat(600));

    let event = evidence::record(&request, &archive, &agreement, laravel::now().timestamp(), None).await?;

    assert_eq!(
        event.signature_image_sha256,
        Some(hex::encode(Sha256::digest(b"assinatura")))
    );
    assert_eq!(event.user_agent.map(|agent| agent.len()), Some(512));

    Ok(())
}

#[laravel::test]
async fn a_new_version_names_the_event_it_supersedes(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let first = create!(PatientAgreement::factory() { patient: &patient }).await?;
    let second = create!(PatientAgreement::factory() { patient: &patient, version: 2 }).await?;
    let request = patient_signing(&user, &patient);

    let original = evidence::record(
        &request,
        &archived(&user, &patient, b"%PDF-1.4 v1").await?,
        &first,
        laravel::now().timestamp(),
        None,
    )
    .await?;
    let replacement = evidence::record(
        &request,
        &archived(&user, &patient, b"%PDF-1.4 v2").await?,
        &second,
        laravel::now().timestamp(),
        Some(&original),
    )
    .await?;

    assert_eq!(original.supersedes_id, None);
    assert_eq!(replacement.supersedes_id, Some(original.id));
    assert_ne!(replacement.document_sha256, original.document_sha256);

    Ok(())
}

#[laravel::test]
async fn a_counter_signature_is_its_own_event_on_the_same_archived_bytes(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = create!(User::factory() {
        council: ProfessionalCouncil::Cro,
        council_registration: "MG-069427",
    })
    .await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let contract = create!(PatientAgreement::factory() { patient: &patient }).await?;
    let archive = archived(&user, &patient, b"%PDF-1.4 contrato").await?;
    let professional_signed_at = at("2026-09-01T12:00:00Z");
    let patient_signed_at = at("2026-09-04T21:45:00Z");
    let mut professional = SignatureRequest::new(
        &patient,
        &user,
        "contrato_pagamento_antecipado",
        "data:image/png;base64,YXNzaW5hdHVyYS1kby1wcm9maXNzaW9uYWw=",
        SignerRole::Professional,
        &user.name,
        SigningChannel::AuthenticatedSession,
    );
    professional.identity_outcome = IdentityChallengeOutcome::AuthenticatedUser;
    professional.signer_council = Some(ProfessionalCouncil::Cro);
    professional.signer_registry = Some("MG-069427".to_owned());
    professional.operator_user_id = Some(user.id);
    professional.terms_key = Some(professional_terms::KEY.to_owned());
    professional.terms_version = Some(professional_terms::CURRENT_VERSION.to_owned());
    professional.standing_terms_accepted_at = Some(at("2026-08-20T10:00:00Z"));
    professional.standing_terms_version = Some(professional_terms::CURRENT_VERSION.to_owned());

    let patient_event = evidence::record(
        &patient_signing(&user, &patient),
        &archive,
        &contract,
        patient_signed_at,
        None,
    )
    .await?;
    let professional_event =
        evidence::record_co_signature(&professional, &archive, &contract, professional_signed_at).await?;

    assert!(professional_event.id > patient_event.id);
    assert!(professional_event.signed_at < patient_event.signed_at);
    assert_eq!(professional_event.document_sha256, patient_event.document_sha256);
    assert_eq!(professional_event.storage_path, patient_event.storage_path);
    assert_ne!(professional_event.verification_code, patient_event.verification_code);
    assert_ne!(professional_event.ulid, patient_event.ulid);
    assert_eq!(professional_event.signer_role, SignerRole::Professional);
    assert_eq!(professional_event.signer_council, Some(ProfessionalCouncil::Cro));
    assert_eq!(professional_event.signer_registry.as_deref(), Some("MG-069427"));
    assert_eq!(
        professional_event.accepted_terms_text.as_deref(),
        Some(professional_terms::CURRENT_TEXT)
    );
    assert_eq!(
        professional_event.signer_standing_terms_accepted_at,
        Some(at("2026-08-20T10:00:00Z"))
    );

    Ok(())
}

#[laravel::test]
async fn a_procedure_consent_is_recorded_against_its_procedure_agreement(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let agreement = ProcedureAgreement::factory().create().await?;
    let archive = archived(&user, &patient, b"%PDF-1.4 termo").await?;
    let mut request = patient_signing(&user, &patient);
    request.document_type = "procedure".to_owned();
    request.document_subtype = Some("toxina_botulinica".to_owned());

    let event = evidence::record(&request, &archive, &agreement, laravel::now().timestamp(), None).await?;

    assert_eq!(event.signable_type, Signable::PROCEDURE_AGREEMENT);
    assert_eq!(event.signable_id, agreement.id);
    assert_eq!(event.document_label(), "Termo de Consentimento — Toxina Botulínica");

    Ok(())
}
