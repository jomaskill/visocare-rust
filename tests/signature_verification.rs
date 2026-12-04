use app::models::{
    IdentityChallengeOutcome, Patient, PatientAgreement, PatientAgreementType, PatientErasure, ProfessionalCouncil,
    SignatureEvent, SignerRole, User,
};
use app::support::signatures::electronic_means_terms;
use app::support::storage::DOCUMENTS;
use laravel::db::Json;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use sha2::{Digest, Sha256};

const PDF: &[u8] = b"%PDF-1.4 autorizacao de imagem assinada";

/// A signed image authorization whose archived bytes still match its hash.
async fn archived_event(patient: &Patient, user: &User) -> laravel::Result<SignatureEvent> {
    let path = format!("user_test/agreements/{}.pdf", laravel::str::ulid());
    let event = create!(SignatureEvent::factory() {
        patient: patient,
        user: user,
        signer_name: patient.name.clone(),
        storage_path: path.as_str(),
        document_sha256: hex::encode(Sha256::digest(PDF)),
        document_byte_size: PDF.len() as i32,
    })
    .await?;

    storage::disk(DOCUMENTS)?.put(&path, PDF.to_vec()).await?;

    Ok(event)
}

#[laravel::test]
async fn the_page_shows_the_document_hash_and_signing_metadata(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = create!(User::factory() {
        council: ProfessionalCouncil::Cro,
        council_registration: "MG-069427",
    })
    .await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Costa" }).await?;
    let event = archived_event(&patient, &user).await?;

    app.get(format!("/verificar/{}", event.verification_code))
        .await
        .assert_ok()
        .assert_head()
        .meta("robots", "noindex, nofollow");

    app.get(format!("/verificar/{}", event.verification_code))
        .await
        .assert_inertia()
        .component("signatures/Verify")
        .equals("intact", true)
        .equals("caveat", serde_json::Value::Null)
        .equals("sha256", &event.document_sha256)
        .equals("document.formattedCode", event.formatted_verification_code())
        .equals("document.label", "Autorização de Uso de Imagem")
        .equals("document.professional", format!("{} — CRO MG-069427", user.name))
        .equals("document.byteSize", PDF.len().to_string())
        .equals("signers.0.role", "Paciente");

    Ok(())
}

#[laravel::test]
async fn the_page_masks_the_signer_name_and_cpf(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Clara Costa" }).await?;
    let event = archived_event(&patient, &user).await?;

    let response = app.get(format!("/verificar/{}", event.verification_code)).await;

    response
        .assert_ok()
        .assert_dont_see("Ana Clara Costa")
        .assert_dont_see("529.982.247-25")
        .assert_dont_see("52998224725");
    response
        .assert_inertia()
        .equals("signers.0.name", "Ana C. C.")
        .equals("signers.0.cpf", "529.***.***-25");

    Ok(())
}

#[laravel::test]
async fn the_page_never_exposes_health_form_data(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let event = archived_event(&patient, &user).await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
        form_data: json!({ "queixa_principal": "Segredo clínico do paciente" }),
        signature_data: "data:image/png;base64,YXNzaW5hdHVyYQ==",
    })
    .await?;

    app.get(format!("/verificar/{}", event.verification_code))
        .await
        .assert_ok()
        .assert_dont_see("Segredo clínico do paciente")
        .assert_dont_see("data:image/png")
        .assert_dont_see(&event.storage_path);

    Ok(())
}

#[laravel::test]
async fn a_corrupted_registry_snapshot_is_never_rendered_as_markup(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let event = create!(SignatureEvent::factory().professional() {
        signer_council: ProfessionalCouncil::Crm,
        signer_registry: "<b>MG-123456</b>",
    })
    .await?;

    let response = app.get(format!("/verificar/{}", event.verification_code)).await;

    response.assert_ok().assert_dont_see("<b>MG-123456</b>");
    response
        .assert_inertia()
        .equals("signers.0.registry", "CRM <b>MG-123456</b>");

    Ok(())
}

#[laravel::test]
async fn the_page_shows_the_accepted_terms_verbatim(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let event = archived_event(&patient, &user).await?;

    app.get(format!("/verificar/{}", event.verification_code))
        .await
        .assert_inertia()
        .equals("acceptedTerms.text", electronic_means_terms::CURRENT_TEXT)
        .equals("acceptedTerms.version", electronic_means_terms::CURRENT_VERSION);

    Ok(())
}

#[laravel::test]
async fn the_page_states_when_the_evidence_record_was_backfilled(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let event = create!(SignatureEvent::factory().backfilled() {
        document_sha256: hex::encode(Sha256::digest(b"%PDF-1.4 legado")),
    })
    .await?;
    storage::disk(DOCUMENTS)?
        .put(&event.storage_path, b"%PDF-1.4 legado".to_vec())
        .await?;

    let response = app.get(format!("/verificar/{}", event.verification_code)).await;

    response
        .assert_ok()
        .assert_see("Registro de evidências criado retroativamente");
    response
        .assert_inertia()
        .equals("intact", true)
        .equals("acceptedTerms", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_declared_identity_is_flagged(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let event = create!(SignatureEvent::factory().through_public_link() {
        identity_challenge: IdentityChallengeOutcome::Declared,
    })
    .await?;

    app.get(format!("/verificar/{}", event.verification_code))
        .await
        .assert_ok()
        .assert_see("A identificação foi declarada pelo próprio signatário");

    Ok(())
}

#[laravel::test]
async fn one_printed_code_lists_every_signer_of_the_document(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let event = archived_event(&patient, &user).await?;
    create!(SignatureEvent::factory().professional() {
        patient: &patient,
        signable_type: event.signable_type.as_str(),
        signable_id: event.signable_id,
        document_sha256: event.document_sha256.as_str(),
        signed_at: event.signed_at + 1.minutes(),
    })
    .await?;
    SignatureEvent::factory().create().await?;

    app.get(format!("/verificar/{}", event.verification_code))
        .await
        .assert_inertia()
        .has_count("signers", 2)
        .equals("signers.0.role", SignerRole::Patient.label())
        .equals("signers.1.role", SignerRole::Professional.label())
        .equals("signers.1.registry", "CRO MG-069427");

    Ok(())
}

#[laravel::test]
async fn the_page_reports_a_tampered_archive(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let event = archived_event(&patient, &user).await?;
    storage::disk(DOCUMENTS)?
        .put(&event.storage_path, b"%PDF adulterado".to_vec())
        .await?;

    app.get(format!("/verificar/{}", event.verification_code))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("intact", false);

    Ok(())
}

#[laravel::test]
async fn a_missing_archive_is_not_confirmed(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let event = SignatureEvent::factory().create().await?;

    app.get(format!("/verificar/{}", event.verification_code))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("intact", false);

    Ok(())
}

#[laravel::test]
async fn a_lowercase_or_hyphenated_code_still_resolves(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let event = archived_event(&patient, &user).await?;

    app.get(format!(
        "/verificar/{}",
        event.formatted_verification_code().to_lowercase()
    ))
    .await
    .assert_ok()
    .assert_inertia()
    .component("signatures/Verify")
    .equals("sha256", &event.document_sha256);

    Ok(())
}

#[laravel::test]
async fn an_unknown_code_is_not_found_and_kept_out_of_search(app: Application) {
    let response = app.get("/verificar/NAOEXISTE001").await;

    response
        .assert_not_found()
        .assert_head()
        .meta("robots", "noindex, nofollow");
    response.assert_inertia().component("signatures/NotFound");
}

#[laravel::test]
async fn a_lawfully_erased_document_is_answered_honestly(app: Application) -> laravel::Result<()> {
    create!(PatientErasure::factory() {
        verification_codes: Json(vec!["ABCD2345EFGH".to_owned()]),
    })
    .await?;

    let response = app.get("/verificar/abcd-2345-efgh").await;

    response.assert_status(410).assert_see("Documento eliminado");
    response.assert_inertia().component("signatures/Erased");

    Ok(())
}

#[laravel::test]
async fn the_page_is_rate_limited(app: Application) {
    for _ in 0..20 {
        app.get("/verificar/NAOEXISTE001").await.assert_not_found();
    }

    app.get("/verificar/NAOEXISTE001").await.assert_status(429);
}
