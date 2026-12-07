use app::models::{
    GuardianRelationship, Patient, PatientAgreement, PatientAgreementType, ProfessionalCouncil, SignatureEvent,
    SignerRole, SigningChannel, User,
};
use app::support::pdf::PdfRenderer;
use app::support::signatures::professional_terms;
use app::support::storage::DOCUMENTS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil;
use serde_json::{Value, json};

const SIGNATURE: &str = "data:image/png;base64,YXNzaW5hdHVyYQ==";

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

fn page_of(patient: &Patient) -> String {
    format!("/patients/{}/agreements/anamnese", patient.id)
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

/// Every mandatory question answered, every in-clinic requirement met, plus
/// `extra` on top.
fn signed_form<'a>(extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut fields: Vec<(&str, &str)> = MANDATORY.iter().skip(1).map(|field| (*field, "0")).collect();

    fields.extend([
        ("queixa_principal", "Dor local"),
        ("signature_data", SIGNATURE),
        ("accepted_electronic_terms", "1"),
        ("identity_attested", "1"),
    ]);

    for (field, value) in extra {
        fields.retain(|(existing, _)| existing != field);
        fields.push((field, value));
    }

    fields
}

async fn current(patient: &Patient) -> laravel::Result<PatientAgreement> {
    Ok(PatientAgreement::current(patient, PatientAgreementType::Anamnese)
        .await?
        .expect("an anamnese"))
}

#[laravel::test]
async fn the_preview_shows_the_completed_document(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Costa" }).await?;

    app.get(format!(
        "{}?queixa_principal=Dor+local&bom_estado_saude=true&tomou_anestesico=true&reacao_anestesico=false\
         &usa_medicamento=true&qual_medicamento=Losartana&doencas[]=Diabetes&doencas[]=Hepatite",
        page_of(&patient)
    ))
    .acting_as(&user)
    .await
    .assert_ok()
    .assert_inertia()
    .component("patients/agreements/Anamnese")
    .satisfies("preview", |html: String| {
        html.contains("Queixa principal:")
            && html.contains("Dor local")
            && html.contains("Bom estado de saúde?</span> Sim")
            && html.contains("Sob tratamento médico?</span> —")
            && html.contains("Teve reação inesperada?</span> Não")
            && html.contains("— Losartana")
            && html.contains("Diabetes, Hepatite")
            && html.contains("TERMO DE RESPONSABILIDADE")
            && html.contains("Ana Costa")
            && html.contains("Gerado por Dra. Emily Souza")
    });

    Ok(())
}

#[laravel::test]
async fn the_preview_escapes_what_was_typed(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.get(format!(
        "{}?queixa_principal=%3Cscript%3Ex%3C%2Fscript%3E",
        page_of(&patient)
    ))
    .acting_as(&user)
    .await
    .assert_inertia()
    .satisfies("preview", |html: String| {
        !html.contains("<script>") && html.contains("&lt;script&gt;") && html.contains("Nenhuma")
    });

    Ok(())
}

#[laravel::test]
async fn the_mandatory_questions_must_be_answered(app: Application) -> laravel::Result<()> {
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(vec![
            ("signature_data", SIGNATURE),
            ("accepted_electronic_terms", "1"),
            ("identity_attested", "1"),
        ])
        .await
        .assert_invalid(&MANDATORY)
        .assert_valid(&[
            "reacao_anestesico",
            "qual_medicamento",
            "doencas",
            "remedio_temperatura_crianca",
        ]);

    assert!(
        PatientAgreement::current(&patient, PatientAgreementType::Anamnese)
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

    assert_eq!(SignatureEvent::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn signing_stores_the_answers_archives_the_pdf_and_records_the_evidence(app: Application) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user, name: "Ana Souza" }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[
            ("tem_alergia", "1"),
            ("qual_alergia", "Dipirona"),
            ("doencas[0]", "Diabetes"),
            ("doencas[1]", "Inexistente"),
        ]))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("patients/Show")
        .flash("toast", "Anamnese assinada com sucesso!");

    let agreement = current(&patient).await?;
    let form_data = agreement.form_data.clone().expect("the answers");

    assert_eq!(form_data["queixa_principal"], json!("Dor local"));
    assert_eq!(form_data["tem_alergia"], json!(true));
    assert_eq!(form_data["qual_alergia"], json!("Dipirona"));
    assert_eq!(form_data["bom_estado_saude"], json!(false));
    assert_eq!(form_data["reacao_anestesico"], Value::Null);
    assert_eq!(form_data["qual_medicamento"], json!(""));
    assert_eq!(form_data["doencas"]["Diabetes"], json!(true));
    assert_eq!(form_data["doencas"]["Hepatite"], json!(false));
    assert_eq!(form_data["doencas"].as_object().map(|doencas| doencas.len()), Some(10));
    assert_eq!(form_data.as_object().map(|answers| answers.len()), Some(24));

    let rendered = pdf.rendered();

    assert_eq!(rendered.len(), 1);
    assert_eq!(rendered[0].view, "agreements.patient.anamnese");
    assert_eq!(rendered[0].data["form_data"], form_data);
    assert_eq!(rendered[0].data["signature_data"], json!(SIGNATURE));

    let path = agreement.storage_path.clone().expect("an archived PDF");
    assert!(path.contains("anamnese_"));
    assert!(documents.exists(&path).await?);

    let event = SignatureEvent::query()
        .filter(SignatureEvent::signable_id.eq(agreement.id))
        .first()
        .await?
        .expect("the evidence");

    assert_eq!(event.document_type, "anamnese");
    assert_eq!(event.signer_role, SignerRole::Patient);
    assert_eq!(event.signing_channel, SigningChannel::InClinic);
    assert_eq!(Some(event.document_sha256), agreement.document_sha256);

    Ok(())
}

#[laravel::test]
async fn the_form_starts_from_the_answers_on_record(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
        form_data: json!({
            "queixa_principal": "Rugas",
            "usa_medicamento": true,
            "qual_medicamento": null,
            "doencas": { "Artrite": true },
            "visits": [{ "date": "01/02", "value": "100" }],
        }),
    })
    .await?;

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("signedAt", Value::Null)
        .equals("answers.queixa_principal", "Rugas")
        .equals("answers.usa_medicamento", true)
        .equals("answers.qual_medicamento", "")
        .equals("answers.sinusite", Value::Null)
        .equals("answers.doencas.Artrite", true)
        .equals("answers.doencas.Diabetes", false)
        .satisfies("answers", |answers: Value| answers.get("visits").is_none());

    Ok(())
}

#[laravel::test]
async fn a_signed_anamnese_is_not_overwritten_without_a_new_via(app: Application) -> laravel::Result<()> {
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
        .satisfies("signedAt", |signed_at: String| signed_at.contains(" às "))
        .equals("answers.queixa_principal", "Dor local");

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[("sinusite", "1")]))
        .await
        .assert_invalid_messages(&[("signature_data", "Este documento já foi assinado")]);

    assert_eq!(current(&patient).await?.id, first.id);

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[("sinusite", "1"), ("replaces_existing", "1")]))
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let second = current(&patient).await?;
    let first = PatientAgreement::find(first.id).await?.expect("the first via");

    assert_eq!(second.version, 2);
    assert_eq!(first.superseded_by_id, Some(second.id));
    assert_eq!(second.form_data.expect("the answers")["sinusite"], json!(true));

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

    let agreement = current(&patient).await?;
    let event = SignatureEvent::query()
        .filter(SignatureEvent::signable_id.eq(agreement.id))
        .first()
        .await?
        .expect("the evidence");

    assert_eq!(event.signer_role, SignerRole::LegalGuardian);
    assert_eq!(event.represented_name.as_deref(), Some("Bia Lima"));
    assert_eq!(event.guardian_relationship, Some(GuardianRelationship::Mae));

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
