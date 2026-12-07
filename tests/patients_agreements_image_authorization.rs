use app::models::{
    GuardianRelationship, IdentityChallengeOutcome, Patient, PatientAgreement, PatientAgreementType,
    ProfessionalCouncil, SignatureEvent, SignerRole, SigningChannel, User,
};
use app::support::pdf::PdfRenderer;
use app::support::signatures::{electronic_means_terms, professional_terms};
use app::support::storage::DOCUMENTS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil;
use serde_json::{Value, json};

const SIGNATURE: &str = "data:image/png;base64,YXNzaW5hdHVyYQ==";

fn page_of(patient: &Patient) -> String {
    format!("/patients/{}/agreements/image-authorization", patient.id)
}

async fn professional() -> laravel::Result<User> {
    create!(User::factory() {
        name: "Dra. Emily Souza",
        council: ProfessionalCouncil::Cro,
        council_registration: "MG-069427",
        electronic_terms_accepted_at: laravel::now(),
        electronic_terms_version: professional_terms::CURRENT_VERSION,
    })
    .await
}

/// The signature form with every in-clinic requirement met and no use of the
/// images authorized, plus `extra` on top.
fn signed_form<'a>(extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut fields = vec![
        ("identification", "sem_identificacao"),
        ("prazo_tipo", "revogacao"),
        ("signature_data", SIGNATURE),
        ("accepted_electronic_terms", "1"),
        ("identity_attested", "1"),
    ];

    for (field, value) in extra {
        fields.retain(|(existing, _)| existing != field);
        fields.push((field, value));
    }

    fields
}

async fn current(patient: &Patient) -> laravel::Result<PatientAgreement> {
    Ok(
        PatientAgreement::current(patient, PatientAgreementType::ImageAuthorization)
            .await?
            .expect("an image authorization"),
    )
}

#[laravel::test]
async fn each_use_is_authorized_separately(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[("allows_divulgacao", "1"), ("allows_ensino", "0")]))
        .await
        .assert_valid(&["signature_data", "prazo_anos"])
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let form_data = current(&patient).await?.form_data.expect("the choices");

    assert_eq!(form_data["finalidades"]["divulgacao"], json!(true));
    assert_eq!(form_data["finalidades"]["ensino"], json!(false));

    Ok(())
}

#[laravel::test]
async fn refusing_every_optional_use_still_produces_a_valid_authorization(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let agreement = current(&patient).await?;

    assert!(agreement.is_signed());
    assert_eq!(agreement.version, 1);
    assert_eq!(
        agreement.form_data,
        Some(json!({
            "finalidades": { "divulgacao": false, "ensino": false },
            "identificacao": "sem_identificacao",
            "prazo": { "tipo": "revogacao", "anos": null },
        }))
    );

    Ok(())
}

#[laravel::test]
async fn the_document_records_the_duration_that_was_chosen(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[
            ("allows_divulgacao", "1"),
            ("prazo_tipo", "anos"),
            ("prazo_anos", "3"),
        ]))
        .await
        .assert_redirect();

    assert_eq!(
        current(&patient).await?.form_data.expect("the choices")["prazo"],
        json!({ "tipo": "anos", "anos": 3 })
    );

    Ok(())
}

#[laravel::test]
async fn a_fixed_duration_requires_the_number_of_years(app: Application) -> laravel::Result<()> {
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[("prazo_tipo", "anos")]))
        .await
        .assert_invalid(&["prazo_anos"]);

    assert!(
        PatientAgreement::current(&patient, PatientAgreementType::ImageAuthorization)
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn the_signature_needs_the_terms_and_the_identity_check(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[
            ("accepted_electronic_terms", "0"),
            ("identity_attested", "0"),
            ("signature_data", "assinatura"),
        ]))
        .await
        .assert_invalid_messages(&[
            ("accepted_electronic_terms", "aceitar a assinatura eletrônica"),
            ("identity_attested", "conferiu a identidade"),
            ("signature_data", "Assine no campo acima"),
        ]);

    Ok(())
}

#[laravel::test]
async fn the_document_carries_the_revocation_clause_and_the_no_penalty_statement(
    app: Application,
) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user, name: "Ana Souza" }).await?;

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("patients/agreements/ImageAuthorization")
        .equals("patient.name", "Ana Souza")
        .equals("signedAt", Value::Null)
        .equals("printUrl", format!("/print/image-authorization/{}", patient.id))
        .equals("signing.requiresGuardian", false)
        .equals("signing.electronicTerms", electronic_means_terms::CURRENT_TEXT)
        .equals("signing.professional.registration", "CRO MG-069427")
        .satisfies("preview", |html: String| {
            html.contains("Posso revogar esta autorização a qualquer tempo")
                && html.contains("art. 8º, § 5º")
                && html.contains("recusar ou revogar esta autorização não afeta")
                && html.contains("Ana Souza")
                && html.contains("portador(a) do CPF nº 529.982.247-25")
                && html.contains("A autorização vale por prazo indeterminado")
                && html.contains("Gerado por Dra. Emily Souza")
        });

    Ok(())
}

#[laravel::test]
async fn the_clinical_record_is_described_as_an_obligation(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("preview", |html: String| {
            html.contains("integram o meu prontuário clínico") && html.contains("Lei nº 13.787/2018")
        });

    Ok(())
}

#[laravel::test]
async fn the_preview_follows_the_choices_as_they_are_made(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.get(format!(
        "{}?allows_ensino=true&identification=com_identificacao&prazo_tipo=anos&prazo_anos=5",
        page_of(&patient)
    ))
    .acting_as(&user)
    .await
    .assert_inertia()
    .satisfies("preview", |html: String| {
        html.contains("&#9746; <strong>Ensino e fins científicos")
            && html.contains("&#9744; <strong>Divulgação")
            && html.contains("com a minha identificação")
            && html.contains("A autorização vale por 5 ano(s)")
    });

    Ok(())
}

#[laravel::test]
async fn signing_archives_the_rendered_pdf_and_records_the_evidence(app: Application) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user, name: "Ana Souza" }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[
            ("allows_ensino", "1"),
            ("identity_document_type", "cnh"),
        ]))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("patients/Show")
        .flash("toast", "Termo assinado com sucesso!");

    let agreement = current(&patient).await?;
    let rendered = pdf.rendered();

    assert_eq!(rendered.len(), 1);
    assert_eq!(rendered[0].view, "agreements.patient.image-authorization");
    assert_eq!(rendered[0].data["agreement_layout"], json!("agreements.layout"));
    assert_eq!(rendered[0].data["signature_data"], json!(SIGNATURE));
    assert_eq!(
        rendered[0].data["form_data"],
        agreement.form_data.clone().expect("the choices")
    );
    assert_eq!(
        rendered[0].data["verification"]["signers"][0]["name"],
        json!("Ana Souza")
    );
    assert_eq!(
        rendered[0].data["verification"]["signers"][0]["identity_document"],
        json!("CNH")
    );

    let path = agreement.storage_path.clone().expect("an archived PDF");
    assert_eq!(agreement.storage_disk.as_deref(), Some(DOCUMENTS));
    assert!(path.contains("autorizacao_imagem_"));
    assert!(documents.exists(&path).await?);
    assert_eq!(agreement.signature_data.as_deref(), Some(SIGNATURE));

    let event = SignatureEvent::query()
        .filter(SignatureEvent::signable_id.eq(agreement.id))
        .first()
        .await?
        .expect("the evidence");

    assert_eq!(event.document_type, "image_authorization");
    assert_eq!(event.signer_role, SignerRole::Patient);
    assert_eq!(event.signer_name, "Ana Souza");
    assert_eq!(event.signing_channel, SigningChannel::InClinic);
    assert_eq!(event.identity_challenge, IdentityChallengeOutcome::AttestedInPerson);
    assert_eq!(event.identity_attested_by_user_id, Some(user.id));
    assert_eq!(event.operator_user_id, Some(user.id));
    assert_eq!(
        event.accepted_terms_version.as_deref(),
        Some(electronic_means_terms::CURRENT_VERSION)
    );
    assert_eq!(Some(event.document_sha256), agreement.document_sha256);
    assert_eq!(event.supersedes_id, None);

    Ok(())
}

#[laravel::test]
async fn a_signed_authorization_is_not_overwritten_without_a_new_via(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_redirect();

    let first = current(&patient).await?;

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("signedAt", |signed_at: String| signed_at.contains(" às "));

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[("allows_divulgacao", "1")]))
        .await
        .assert_invalid_messages(&[("signature_data", "Este documento já foi assinado")]);

    assert_eq!(current(&patient).await?.id, first.id);

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[("allows_divulgacao", "1"), ("replaces_existing", "1")]))
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let second = current(&patient).await?;
    let first = PatientAgreement::find(first.id).await?.expect("the first via");

    assert_eq!(second.version, 2);
    assert_eq!(first.superseded_by_id, Some(second.id));
    assert!(first.superseded_at.is_some());
    assert_eq!(
        second.form_data.expect("the choices")["finalidades"]["divulgacao"],
        json!(true)
    );

    let replaced = SignatureEvent::query()
        .filter(SignatureEvent::signable_id.eq(first.id))
        .first()
        .await?
        .expect("the first evidence");
    let replacing = SignatureEvent::query()
        .filter(SignatureEvent::signable_id.eq(second.id))
        .first()
        .await?
        .expect("the second evidence");

    assert_eq!(replacing.supersedes_id, Some(replaced.id));

    Ok(())
}

#[laravel::test]
async fn a_minor_signs_through_their_guardian(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let today = laravel::now().timestamp().in_tz("America/Sao_Paulo")?.date();
    let patient = create!(Patient::factory() {
        user: &user,
        name: "Bia Lima",
        cpf: "529.982.247-25",
        birth_date: civil::date(today.year() - 15, 1, 1),
    })
    .await?;

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("signing.requiresGuardian", true);

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_invalid(&["guardian_name", "guardian_cpf", "guardian_relationship"]);

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[
            ("guardian_name", "Carla Lima"),
            ("guardian_cpf", "111.444.777-35"),
            ("guardian_relationship", "mae"),
        ]))
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let patient = Patient::find(patient.id).await?.expect("the patient");
    assert_eq!(patient.guardian_name.as_deref(), Some("Carla Lima"));
    assert_eq!(patient.guardian_relationship, Some(GuardianRelationship::Mae));

    let agreement = current(&patient).await?;
    let event = SignatureEvent::query()
        .filter(SignatureEvent::signable_id.eq(agreement.id))
        .first()
        .await?
        .expect("the evidence");

    assert_eq!(event.signer_role, SignerRole::LegalGuardian);
    assert_eq!(event.signer_name, "Carla Lima");
    assert_eq!(event.signer_cpf.as_deref(), Some("111.444.777-35"));
    assert_eq!(event.represented_name.as_deref(), Some("Bia Lima"));
    assert_eq!(event.guardian_relationship, Some(GuardianRelationship::Mae));

    Ok(())
}

#[laravel::test]
async fn a_professional_without_a_registry_cannot_sign(app: Application) -> laravel::Result<()> {
    let _pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_invalid(&["professional_registry"]);

    assert!(
        PatientAgreement::current(&patient, PatientAgreementType::ImageAuthorization)
            .await?
            .is_none()
    );

    Ok(())
}

/// Chromium at a path where there is none, so every print fails to launch.
fn without_chromium() -> Application {
    app::testing::configure()
        .with_env("CHROMIUM_PATH", "/nonexistent/chromium")
        .create()
}

#[laravel::test(app = without_chromium)]
async fn nothing_is_signed_when_the_pdf_cannot_be_printed(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_invalid_messages(&[("signature_data", "Não foi possível gerar o PDF")]);

    assert!(
        PatientAgreement::current(&patient, PatientAgreementType::ImageAuthorization)
            .await?
            .is_none()
    );
    assert_eq!(SignatureEvent::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_unsigned_draft_is_filled_in_and_its_pdf_discarded(app: Application) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    documents.put("drafts/autorizacao.pdf", "rascunho").await?;
    let draft = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ImageAuthorization,
        storage_disk: DOCUMENTS,
        storage_path: "drafts/autorizacao.pdf",
    })
    .await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_redirect();

    let signed = current(&patient).await?;

    assert_eq!(signed.id, draft.id);
    assert_eq!(signed.version, draft.version);
    assert!(signed.is_signed());
    assert_ne!(signed.storage_path.as_deref(), Some("drafts/autorizacao.pdf"));
    assert!(!documents.exists("drafts/autorizacao.pdf").await?);

    Ok(())
}

#[laravel::test]
async fn another_professionals_patient_is_not_found(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = Patient::factory().challengeable().create().await?;

    app.get(page_of(&patient)).acting_as(&user).await.assert_not_found();

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_not_found();

    Ok(())
}
