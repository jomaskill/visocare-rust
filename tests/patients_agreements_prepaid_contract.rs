use app::models::{
    IdentityChallengeOutcome, Patient, PatientAgreement, PatientAgreementType, PendingSignature, ProfessionalCouncil,
    SignatureEvent, SignerRole, SigningChannel, SigningLinkIssuance, User,
};
use app::support::pdf::PdfRenderer;
use app::support::signatures::{content_hash, professional_terms};
use app::support::storage::DOCUMENTS;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const SIGNATURE: &str = "data:image/png;base64,YXNzaW5hdHVyYQ==";
const PROFESSIONAL_SIGNATURE: &str = "data:image/png;base64,YXNzaW5hdHVyYS1kYS1wcm9maXNzaW9uYWw=";
const KIND: PatientAgreementType = PatientAgreementType::ContratoPagamentoAntecipado;

fn page_of(patient: &Patient) -> String {
    format!("/patients/{}/agreements/contrato-pagamento-antecipado", patient.id)
}

fn contract_page(patient: &Patient, contract: &PatientAgreement) -> String {
    format!("{}/{}", page_of(patient), contract.id)
}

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

/// An uneven schedule: four payments, different amounts, no monthly cadence.
fn schedule() -> Value {
    json!([
        { "vencimento": "2026-08-20", "valor": "400,00" },
        { "vencimento": "2026-09-10", "valor": "300,00" },
        { "vencimento": "2026-09-30", "valor": "200,00" },
        { "vencimento": "2026-10-10", "valor": "300,00" },
    ])
}

fn terms() -> Value {
    json!({
        "procedimento": "Toxina botulínica",
        "num_sessoes": "1 aplicação",
        "valor_total": "1.200,00",
        "parcelas": schedule(),
        "prazo_execucao": "30",
    })
}

fn with(mut terms: Value, field: &str, value: Value) -> Value {
    terms[field] = value;
    terms
}

fn signature() -> Value {
    json!({
        "signature_data": SIGNATURE,
        "accepted_electronic_terms": true,
        "identity_attested": true,
    })
}

async fn contracts(patient: &Patient) -> laravel::Result<Vec<PatientAgreement>> {
    PatientAgreement::query()
        .filter(PatientAgreement::patient_id.eq(patient.id))
        .filter(PatientAgreement::kind.eq(KIND))
        .order_by(PatientAgreement::id.asc())
        .get()
        .await
}

async fn sole_contract(patient: &Patient) -> laravel::Result<PatientAgreement> {
    let [contract] = <[PatientAgreement; 1]>::try_from(contracts(patient).await?).expect("one contract");

    Ok(contract)
}

async fn events_by(role: SignerRole) -> laravel::Result<Vec<SignatureEvent>> {
    SignatureEvent::query()
        .filter(SignatureEvent::signer_role.eq(role))
        .get()
        .await
}

async fn generate(
    app: &Application,
    user: &User,
    patient: &Patient,
    terms: Value,
) -> laravel::Result<PatientAgreement> {
    app.post(page_of(patient))
        .acting_as(user)
        .json(terms)
        .await
        .assert_redirect();

    let contract = contracts(patient).await?.pop().expect("the generated contract");

    Ok(contract)
}

#[laravel::test]
async fn the_page_opens_on_a_blank_contract(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user, name: "Ana Costa" }).await?;

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("patients/agreements/PrepaidContract")
        .equals("patient.name", "Ana Costa")
        .equals("hasContractData", true)
        .equals("contract", Value::Null)
        .equals("preview", Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_contract_cannot_be_generated_while_the_patient_has_no_cpf_or_address(
    app: Application,
) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .json(terms())
        .await
        .assert_invalid_messages(&[("patient_identity", "Preencha o CPF e o endereço do paciente")]);

    assert!(contracts(&patient).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn the_contract_cannot_be_signed_while_the_patient_has_no_cpf_or_address(
    app: Application,
) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let contract = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: KIND,
        form_data: terms(),
    })
    .await?;

    app.post(format!("{}/signature", contract_page(&patient, &contract)))
        .acting_as(&user)
        .json(signature())
        .await
        .assert_invalid(&["patient_identity"]);

    assert!(!sole_contract(&patient).await?.is_signed());
    assert_eq!(SignatureEvent::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_payment_plan_is_required_before_the_contract_is_generated(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .json(json!({
            "procedimento": "",
            "num_sessoes": "",
            "valor_total": "",
            "parcelas": [{ "vencimento": "", "valor": "" }],
            "prazo_execucao": "30",
        }))
        .await
        .assert_invalid(&[
            "procedimento",
            "num_sessoes",
            "valor_total",
            "parcelas.0.vencimento",
            "parcelas.0.valor",
        ])
        .assert_valid(&["areas", "insumo", "valor_sessao_avulsa", "prazo_execucao"]);

    assert!(contracts(&patient).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn the_schedule_must_add_up_to_the_contract_total(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .json(with(terms(), "valor_total", json!("1.500,00")))
        .await
        .assert_invalid_messages(&[(
            "parcelas",
            "A soma das parcelas (R$ 1.200,00) não confere com o valor total (R$ 1.500,00).",
        )]);

    assert!(contracts(&patient).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn generating_archives_the_draft_applies_the_professional_signature_and_issues_a_link(
    app: Application,
) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let pdf = app.swap(PdfRenderer::fake());
    app.freeze_second();
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    let response = app.post(page_of(&patient)).acting_as(&user).json(terms()).await;

    let contract = sole_contract(&patient).await?;
    response.assert_redirect_to(contract_page(&patient, &contract));

    assert!(!contract.is_signed());
    assert_eq!(contract.version, 1);
    assert_eq!(contract.storage_url, None);
    assert_eq!(contract.storage_disk.as_deref(), Some(DOCUMENTS));
    let path = contract.storage_path.clone().expect("the draft PDF");
    assert!(path.contains("/agreements/contrato_pagamento_antecipado_rascunho_"));
    assert!(documents.exists(&path).await?);

    let form_data = contract.form_data.clone().expect("the figures");
    assert_eq!(
        form_data,
        json!({
            "procedimento": "Toxina botulínica",
            "areas": "",
            "num_sessoes": "1 aplicação",
            "insumo": "",
            "valor_total": "1.200,00",
            "parcelas": schedule(),
            "prazo_execucao": "30",
            "valor_sessao_avulsa": "",
        })
    );

    let rendered = pdf.rendered();
    assert_eq!(rendered.len(), 1);
    assert_eq!(rendered[0].view, "agreements.patient.contrato-pagamento-antecipado");
    assert_eq!(rendered[0].data["blank_dates"], json!(true));
    assert_eq!(rendered[0].data["signature_data"], Value::Null);
    assert_eq!(
        rendered[0].data["professional_signature"],
        json!(PROFESSIONAL_SIGNATURE)
    );

    let [pending] = <[PendingSignature; 1]>::try_from(PendingSignature::query().get().await?).expect("one");
    assert_eq!(pending.signable_type, r"App\Models\PatientAgreement");
    assert_eq!(pending.signable_id, contract.id);
    assert_eq!(pending.user_id, user.id);
    assert_eq!(pending.signer_role, SignerRole::Professional);
    assert_eq!(pending.signer_cpf.as_deref(), Some("529.982.247-25"));
    assert_eq!(pending.signer_registry.as_deref(), Some("MG-069427"));
    assert_eq!(
        pending.signature_image_sha256,
        content_hash::of_raw(PROFESSIONAL_SIGNATURE)
    );
    assert_eq!(pending.content_sha256, content_hash::of(&form_data));
    assert_eq!(pending.applied_at, laravel::now().timestamp());
    assert!(pending.ip_address.is_some());
    assert_eq!(pending.consumed_at, None);

    let [issuance] = <[SigningLinkIssuance; 1]>::try_from(SigningLinkIssuance::query().get().await?).expect("one");
    assert_eq!(issuance.document_type, "contrato-pagamento-antecipado");
    assert_eq!(issuance.model_id, contract.id);

    app.get(contract_page(&patient, &contract))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("patients/agreements/PrepaidContract")
        .equals("contract.id", contract.id)
        .equals("contract.issuance", issuance.ulid.to_string())
        .equals("contract.professionalSignatureIsStale", false)
        .satisfies("contract.professionalSignedAt", |at: String| {
            at.ends_with("(horário de Brasília)")
        })
        .equals("contract.formData.valor_total", "1.200,00");

    Ok(())
}

#[laravel::test]
async fn the_preview_carries_both_parties_and_the_fixed_conditions(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let contract = generate(&app, &user, &patient, terms()).await?;

    app.get(contract_page(&patient, &contract))
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("preview", |html: String| {
            html.contains("Assinatura da profissional")
                && html.contains(PROFESSIONAL_SIGNATURE)
                && html.contains("CONTRATANTE")
                && !html.contains("Testemunha")
                && !html.contains("ANEXOS:")
                // The layout's lone patient signature is replaced by the two-party block.
                && !html.contains("Assinatura do paciente ou responsável legal")
                && html.contains("10% (dez por cento)")
                && html.contains("Somente após a quitação integral do preço")
                && html.contains("domicílio do CONTRATANTE")
                && html.contains("inscrito(a) sob o registro profissional CRM MG-069427")
                && html.contains("CPF nº 529.982.247-25")
                && html.contains("Rua das Flores, 123, Apto 4 — Centro, São Paulo/SP, CEP 01001-000")
                // The uneven schedule prints date by date.
                && html.contains("CRONOGRAMA DE PAGAMENTOS")
                && html.contains("20/08/2026 (quinta-feira)")
                && html.contains("30/09/2026 (quarta-feira)")
                && html.contains("4 pagamentos")
                && html.contains("<strong>R$ 1.200,00</strong>")
        });

    Ok(())
}

#[laravel::test]
async fn the_schedule_is_stored_in_due_date_order(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    let mut reversed = schedule();
    reversed.as_array_mut().expect("a list").reverse();

    let contract = generate(&app, &user, &patient, with(terms(), "parcelas", reversed)).await?;

    app.post(format!("{}/signature", contract_page(&patient, &contract)))
        .acting_as(&user)
        .json(signature())
        .await
        .assert_redirect_to(format!("/patients/{}/agreements", patient.id));

    let contract = sole_contract(&patient).await?;
    let due: Vec<Value> = contract.form_data.expect("the figures")["parcelas"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|parcela| parcela["vencimento"].clone())
        .collect();

    assert_eq!(
        due,
        [
            json!("2026-08-20"),
            json!("2026-09-10"),
            json!("2026-09-30"),
            json!("2026-10-10")
        ]
    );

    Ok(())
}

#[laravel::test]
async fn signing_at_the_counter_evidences_both_signers_on_one_document(app: Application) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user, name: "Ana Costa" }).await?;

    // The clinic generates the contract on the 1st; the patient signs on the 4th.
    app.travel_to(civil::date(2026, 9, 1).at(13, 0, 0, 0).in_tz("UTC")?);
    let draft = generate(&app, &user, &patient, terms()).await?;
    let draft_path = draft.storage_path.clone().expect("the draft PDF");

    app.travel_to(civil::date(2026, 9, 4).at(18, 45, 0, 0).in_tz("UTC")?);
    app.post(format!("{}/signature", contract_page(&patient, &draft)))
        .acting_as(&user)
        .json(signature())
        .follow_redirects()
        .await
        .assert_inertia()
        .component("patients/Agreements")
        .flash("toast", "Contrato assinado com sucesso!");

    let contract = sole_contract(&patient).await?;
    assert_eq!(contract.id, draft.id);
    assert!(contract.is_signed());
    let signed_path = contract.storage_path.clone().expect("the signed PDF");
    assert_ne!(signed_path, draft_path);
    assert!(documents.exists(&signed_path).await?);
    assert!(!documents.exists(&draft_path).await?);

    let rendered = pdf.rendered();
    let signed = rendered.last().expect("the signed render");
    assert_eq!(signed.data["professional_signature"], json!(PROFESSIONAL_SIGNATURE));
    assert_eq!(signed.data["signature_data"], json!(SIGNATURE));
    assert_eq!(signed.data["date_line"], json!("04 de setembro de 2026"));
    assert_eq!(
        signed.data["verification"]["signers"][1]["signed_at"],
        json!("01/09/2026 10:00:00 (horário de Brasília)")
    );
    assert_eq!(
        signed.data["verification"]["signers"][1]["channel"],
        json!("No sistema, em sessão autenticada do profissional")
    );

    let [patient_event] = <[SignatureEvent; 1]>::try_from(events_by(SignerRole::Patient).await?).expect("one");
    let [professional_event] =
        <[SignatureEvent; 1]>::try_from(events_by(SignerRole::Professional).await?).expect("one");

    assert_eq!(patient_event.signer_name, "Ana Costa");
    assert_eq!(patient_event.document_type, "contrato_pagamento_antecipado");
    assert_eq!(
        patient_event.signed_at,
        civil::date(2026, 9, 4).at(18, 45, 0, 0).in_tz("UTC")?.timestamp()
    );
    assert_eq!(
        professional_event.signed_at,
        civil::date(2026, 9, 1).at(13, 0, 0, 0).in_tz("UTC")?.timestamp()
    );
    assert_eq!(professional_event.document_sha256, patient_event.document_sha256);
    assert_ne!(professional_event.verification_code, patient_event.verification_code);
    assert_eq!(professional_event.signing_channel, SigningChannel::AuthenticatedSession);
    assert_eq!(
        professional_event.identity_challenge,
        IdentityChallengeOutcome::AuthenticatedUser
    );
    assert_eq!(professional_event.operator_user_id, Some(user.id));
    assert_eq!(professional_event.signer_cpf.as_deref(), Some("529.982.247-25"));
    assert_eq!(professional_event.signer_registry.as_deref(), Some("MG-069427"));
    assert_eq!(
        professional_event.accepted_terms_key.as_deref(),
        Some("aceite_meio_eletronico_profissional")
    );
    assert!(
        professional_event
            .accepted_terms_text
            .as_deref()
            .is_some_and(|text| text.contains("uso exclusivo"))
    );
    assert_eq!(
        professional_event.signer_standing_terms_version.as_deref(),
        Some(professional_terms::CURRENT_VERSION)
    );

    let pending = PendingSignature::query().first().await?.expect("the pending signature");
    assert!(pending.consumed_at.is_some());
    assert_eq!(pending.signature_event_id, Some(professional_event.id));

    Ok(())
}

#[laravel::test]
async fn the_professional_signature_snapshot_survives_a_later_change_to_their_account(
    app: Application,
) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let mut user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let contract = generate(&app, &user, &patient, terms()).await?;

    update!(user {
        council_registration: Some("MG-999999".to_owned()),
        signature_data: Some("data:image/png;base64,YXNzaW5hdHVyYS1ub3Zh".to_owned()),
    })
    .await?;

    app.post(format!("{}/signature", contract_page(&patient, &contract)))
        .acting_as(&user)
        .json(signature())
        .await
        .assert_redirect();

    let [event] = <[SignatureEvent; 1]>::try_from(events_by(SignerRole::Professional).await?).expect("one");

    assert_eq!(
        event.signature_image_sha256.as_deref(),
        Some(hex::encode(Sha256::digest(b"assinatura-da-profissional")).as_str())
    );
    assert_eq!(event.signer_registry.as_deref(), Some("MG-069427"));

    Ok(())
}

#[laravel::test]
async fn a_signature_applied_to_other_figures_is_not_carried_onto_the_contract(
    app: Application,
) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let contract = generate(&app, &user, &patient, terms()).await?;

    update!(PendingSignature::query() {
        content_sha256: content_hash::of(&json!({ "valor_total": "900,00" })),
    })
    .await?;

    app.get(contract_page(&patient, &contract))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("contract.professionalSignatureIsStale", true);

    app.post(format!("{}/signature", contract_page(&patient, &contract)))
        .acting_as(&user)
        .json(signature())
        .await
        .assert_redirect();

    let [event] = <[SignatureEvent; 1]>::try_from(events_by(SignerRole::Professional).await?).expect("one");
    assert_eq!(
        event.signed_content_sha256,
        Some(content_hash::of(&contract.form_data.expect("figures")))
    );

    // The stale signature never became evidence.
    let pending = PendingSignature::query().first().await?.expect("the pending signature");
    assert_eq!(pending.consumed_at, None);

    Ok(())
}

#[laravel::test]
async fn regenerating_rewrites_the_same_contract_and_replaces_the_professional_signature(
    app: Application,
) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let first = generate(&app, &user, &patient, terms()).await?;
    let first_path = first.storage_path.clone().expect("the first draft");
    let first_pending = PendingSignature::query()
        .first()
        .await?
        .expect("the first signature")
        .id;

    // The draft filename carries second precision.
    app.travel(2.seconds());

    app.put(contract_page(&patient, &first))
        .acting_as(&user)
        .json(json!({
            "procedimento": "Toxina botulínica",
            "num_sessoes": "2 aplicações",
            "valor_total": "2.000,00",
            "parcelas": [{ "vencimento": "2026-09-20", "valor": "2.000,00" }],
            "prazo_execucao": "30",
        }))
        .await
        .assert_redirect_to(contract_page(&patient, &first));

    let second = sole_contract(&patient).await?;
    assert_eq!(second.id, first.id);
    assert_eq!(
        second.form_data.clone().expect("figures")["valor_total"],
        json!("2.000,00")
    );

    let second_path = second.storage_path.clone().expect("the second draft");
    assert!(documents.exists(&second_path).await?);
    assert!(!documents.exists(&first_path).await?);

    let [pending] = <[PendingSignature; 1]>::try_from(PendingSignature::query().get().await?).expect("one");
    assert_ne!(pending.id, first_pending);
    assert_eq!(
        pending.content_sha256,
        content_hash::of(&second.form_data.expect("figures"))
    );

    assert_eq!(SigningLinkIssuance::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn deleting_the_contract_discards_its_file_its_pending_signature_and_the_row(
    app: Application,
) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let contract = generate(&app, &user, &patient, terms()).await?;
    let path = contract.storage_path.clone().expect("the draft");

    app.delete(contract_page(&patient, &contract))
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("patients/agreements/PrepaidContract")
        .flash("toast", "Contrato excluído.");

    assert!(contracts(&patient).await?.is_empty());
    assert!(!documents.exists(&path).await?);
    assert_eq!(PendingSignature::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_signed_contract_can_be_neither_edited_nor_deleted_nor_signed_again(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let contract = generate(&app, &user, &patient, terms()).await?;

    app.post(format!("{}/signature", contract_page(&patient, &contract)))
        .acting_as(&user)
        .json(signature())
        .await
        .assert_redirect();

    app.get(contract_page(&patient, &contract))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/patients/{}/agreements", patient.id));

    app.put(contract_page(&patient, &contract))
        .acting_as(&user)
        .json(terms())
        .await
        .assert_forbidden();

    app.delete(contract_page(&patient, &contract))
        .acting_as(&user)
        .await
        .assert_forbidden();

    app.post(format!("{}/signature", contract_page(&patient, &contract)))
        .acting_as(&user)
        .json(signature())
        .await
        .assert_invalid_messages(&[("signature_data", "Este contrato já foi assinado.")]);

    assert_eq!(events_by(SignerRole::Patient).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_patient_can_hold_several_prepaid_contracts_at_once(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    let first = generate(&app, &user, &patient, terms()).await?;
    app.post(format!("{}/signature", contract_page(&patient, &first)))
        .acting_as(&user)
        .json(signature())
        .await
        .assert_redirect();

    let second = generate(
        &app,
        &user,
        &patient,
        json!({
            "procedimento": "Preenchimento labial",
            "num_sessoes": "2 sessões",
            "valor_total": "2.400,00",
            "parcelas": [
                { "vencimento": "2026-08-25", "valor": "1.200,00" },
                { "vencimento": "2026-09-25", "valor": "1.200,00" },
            ],
            "prazo_execucao": "30",
        }),
    )
    .await?;
    assert_ne!(second.id, first.id);

    app.post(format!("{}/signature", contract_page(&patient, &second)))
        .acting_as(&user)
        .json(signature())
        .await
        .assert_redirect();

    let contracts = contracts(&patient).await?;
    let procedures: Vec<Value> = contracts
        .iter()
        .map(|contract| contract.form_data.clone().expect("figures")["procedimento"].clone())
        .collect();

    assert_eq!(procedures, [json!("Toxina botulínica"), json!("Preenchimento labial")]);
    assert!(
        contracts
            .iter()
            .all(|contract| contract.is_signed() && contract.superseded_at.is_none())
    );

    Ok(())
}

#[laravel::test]
async fn a_professional_without_a_stored_signature_cannot_generate_a_contract(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = create!(User::factory() {
        council: ProfessionalCouncil::Crm,
        council_registration: "MG-069427",
        electronic_terms_accepted_at: laravel::now(),
        electronic_terms_version: professional_terms::CURRENT_VERSION,
    })
    .await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .json(terms())
        .await
        .assert_invalid_messages(&[("professional_identity", "Cadastre sua assinatura em Configurações")]);

    assert!(contracts(&patient).await?.is_empty());
    assert_eq!(PendingSignature::query().count().await?, 0);

    Ok(())
}

/// Chromium at a path where there is none, so every print fails to launch.
fn without_chromium() -> Application {
    app::testing::configure()
        .with_env("CHROMIUM_PATH", "/nonexistent/chromium")
        .create()
}

#[laravel::test(app = without_chromium)]
async fn nothing_is_written_while_no_pdf_can_be_rendered(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .json(terms())
        .await
        .assert_invalid(&["contract"]);

    assert!(contracts(&patient).await?.is_empty());
    assert_eq!(PendingSignature::query().count().await?, 0);
    assert_eq!(SigningLinkIssuance::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_patient_who_cannot_be_challenged_gets_the_contract_but_no_link(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user }).await?;
    let contract = generate(&app, &user, &patient, terms()).await?;

    assert_eq!(SigningLinkIssuance::query().count().await?, 0);

    app.get(contract_page(&patient, &contract))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("linkAllowed", false)
        .equals("contract.issuance", Value::Null);

    Ok(())
}

#[laravel::test]
async fn another_professionals_patient_is_not_found(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = Patient::factory().challengeable().create().await?;
    let contract = create!(PatientAgreement::factory() { patient: &patient, kind: KIND }).await?;

    app.get(page_of(&patient)).acting_as(&user).await.assert_not_found();

    app.post(page_of(&patient))
        .acting_as(&user)
        .json(terms())
        .await
        .assert_not_found();

    app.get(contract_page(&patient, &contract))
        .acting_as(&user)
        .await
        .assert_not_found();

    app.delete(contract_page(&patient, &contract))
        .acting_as(&user)
        .await
        .assert_not_found();

    app.post(format!("{}/signature", contract_page(&patient, &contract)))
        .acting_as(&user)
        .json(signature())
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_contract_of_another_patient_is_not_found_under_this_one(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;
    let other = create!(Patient::factory().challengeable() { user: &user }).await?;
    let contract = create!(PatientAgreement::factory() { patient: &other, kind: KIND }).await?;

    app.get(contract_page(&patient, &contract))
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_identity_is_saved_from_the_contract_page(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.put(format!("{}/identity", page_of(&patient)))
        .acting_as(&user)
        .form([
            ("cpf", "529.982.247-25"),
            ("cep", "01001-000"),
            ("logradouro", "Rua das Flores"),
            ("numero", "123"),
            ("bairro", "Centro"),
            ("cidade", "São Paulo"),
            ("uf", "SP"),
        ])
        .await
        .assert_redirect();

    assert!(
        Patient::find(patient.id)
            .await?
            .expect("the patient")
            .has_contract_data()
    );

    Ok(())
}
