use app::models::{
    Patient, PatientAgreement, PatientAgreementType, ProfessionalCouncil, SignatureEvent, SignerRole,
    SigningLinkIssuance, User,
};
use app::support::pdf::PdfRenderer;
use app::support::signatures::professional_terms;
use app::support::storage::DOCUMENTS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const SIGNATURE: &str = "data:image/png;base64,YXNzaW5hdHVyYQ==";
const KIND: PatientAgreementType = PatientAgreementType::ContratoPrestacaoServicos;

fn page_of(patient: &Patient) -> String {
    format!("/patients/{}/agreements/contrato-servicos", patient.id)
}

fn relaxed_app() -> Application {
    app::testing::configure()
        .with_env("SIGNATURES_REQUIRE_CHALLENGE_DATA", "false")
        .create()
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

fn figures<'a>() -> Vec<(&'a str, &'a str)> {
    vec![
        ("procedimentos", "Toxina botulínica"),
        ("num_sessoes", "1 sessão"),
        ("valor_total", "1.200,00"),
        ("forma_pagamento", "Cartão de crédito"),
    ]
}

/// The contract with its figures and every in-clinic requirement met, plus
/// `extra` on top.
fn signed_form<'a>(extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut fields = figures();
    fields.extend([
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

async fn contracts(patient: &Patient) -> laravel::Result<Vec<PatientAgreement>> {
    PatientAgreement::query()
        .filter(PatientAgreement::patient_id.eq(patient.id))
        .order_by(PatientAgreement::id.asc())
        .get()
        .await
}

#[laravel::test]
async fn the_page_previews_the_full_contract(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user, name: "Ana Costa" }).await?;

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("patients/agreements/ServiceContract")
        .equals("patient.name", "Ana Costa")
        .equals("signedAt", Value::Null)
        .equals("hasContractData", true)
        .equals("draft", Value::Null)
        .equals("identity.cpf", "529.982.247-25")
        .equals("printUrl", format!("/print/contrato-prestacao-servicos/{}", patient.id))
        .satisfies("preview", |html: String| {
            html.contains("agreement-document-preview contract")
                && html.contains("DO OBJETO DO CONTRATO:")
                && html.contains("OBRIGAÇÕES DO(A) PACIENTE CONTRATANTE:")
                && html.contains("DA RESCISÃO CONTRATUAL:")
                && html.contains("CPF nº 529.982.247-25")
                && html.contains("residente e domiciliado(a) em")
                && html.contains("Rua das Flores, 123, Apto 4 — Centro, São Paulo/SP, CEP 01001-000")
                && html.contains("<strong>PROFISSIONAL:</strong> Dra. Emily Souza")
                && html.contains("Procedimentos: <strong>________________________________</strong>")
        });

    Ok(())
}

#[laravel::test]
async fn the_preview_follows_the_figures_as_they_are_typed(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user }).await?;

    app.get(format!(
        "{}?procedimentos=Bioestimulador&num_sessoes=3%20sess%C3%B5es&valor_total=2.300%2C00&forma_pagamento=PIX",
        page_of(&patient)
    ))
    .acting_as(&user)
    .await
    .assert_inertia()
    .satisfies("preview", |html: String| {
        html.contains("Procedimentos: <strong>Bioestimulador</strong>")
            && html.contains("Número de sessões: <strong>3 sessões</strong>")
            && html.contains("<strong>R$ 2.300,00</strong>")
            && html.contains("<strong>PIX</strong>")
    });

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

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("hasContractData", false);

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_invalid_messages(&[("patient_identity", "Preencha o CPF e o endereço do paciente")]);

    assert!(contracts(&patient).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn an_address_alone_does_not_satisfy_the_gate(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().with_address() { user: &user }).await?;

    app.post(format!("{}/draft", page_of(&patient)))
        .acting_as(&user)
        .form(figures())
        .await
        .assert_invalid(&["patient_identity"]);

    assert!(contracts(&patient).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn saving_the_identity_on_the_contract_page_unblocks_it(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.put(format!("{}/identity", page_of(&patient)))
        .acting_as(&user)
        .form([
            ("cpf", "529.982.247-25"),
            ("cep", "01001-000"),
            ("logradouro", "Rua das Flores"),
            ("numero", "123"),
            ("complemento", ""),
            ("bairro", "Centro"),
            ("cidade", "São Paulo"),
            ("uf", "SP"),
        ])
        .await
        .assert_valid(&["cpf", "uf"])
        .assert_redirect();

    let patient = Patient::find(patient.id).await?.expect("the patient");

    assert!(patient.has_contract_data());
    assert_eq!(patient.uf.as_deref(), Some("SP"));
    assert_eq!(patient.complemento, None);

    Ok(())
}

#[laravel::test]
async fn saving_the_identity_requires_every_field_but_complemento(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.put(format!("{}/identity", page_of(&patient)))
        .acting_as(&user)
        .form([("cpf", "")])
        .await
        .assert_invalid(&["cpf", "cep", "logradouro", "numero", "bairro", "cidade", "uf"])
        .assert_valid(&["complemento", "birth_date"]);

    app.put(format!("{}/identity", page_of(&patient)))
        .acting_as(&user)
        .form([("cpf", "111.111.111-11")])
        .await
        .assert_invalid(&["cpf"]);

    Ok(())
}

#[laravel::test]
async fn signing_archives_the_contract_with_its_figures(app: Application) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user, name: "Ana Costa" }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[("valor_total", "2.300,00")]))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("patients/Agreements")
        .flash("toast", "Contrato assinado com sucesso!");

    let [contract] = <[PatientAgreement; 1]>::try_from(contracts(&patient).await?).expect("one contract");

    assert_eq!(contract.kind, KIND);
    assert!(contract.is_signed());
    assert_eq!(contract.version, 1);
    assert_eq!(
        contract.form_data,
        Some(json!({
            "procedimentos": "Toxina botulínica",
            "num_sessoes": "1 sessão",
            "valor_total": "2.300,00",
            "forma_pagamento": "Cartão de crédito",
        }))
    );

    let rendered = pdf.rendered();
    assert_eq!(rendered.len(), 1);
    assert_eq!(rendered[0].view, "agreements.patient.contrato-prestacao-servicos");
    assert_eq!(
        rendered[0].data["patient"]["address"],
        json!("Rua das Flores, 123, Apto 4 — Centro, São Paulo/SP, CEP 01001-000")
    );

    let path = contract.storage_path.clone().expect("an archived PDF");
    assert!(path.contains("contrato_servicos_"));
    assert!(documents.exists(&path).await?);

    let event = SignatureEvent::query()
        .filter(SignatureEvent::signable_id.eq(contract.id))
        .first()
        .await?
        .expect("the evidence");

    assert_eq!(event.document_type, "contrato_prestacao_servicos");
    assert_eq!(event.signer_role, SignerRole::Patient);
    assert_eq!(event.signer_name, "Ana Costa");

    Ok(())
}

#[laravel::test]
async fn the_figures_are_required_to_sign(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form([("signature_data", SIGNATURE)])
        .await
        .assert_invalid(&["procedimentos", "num_sessoes", "valor_total", "forma_pagamento"]);

    Ok(())
}

#[laravel::test]
async fn a_signed_contract_is_replaced_only_by_a_new_via(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_redirect();

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("signedAt", |signed_at: String| signed_at.contains(" às "));

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_invalid_messages(&[("signature_data", "Este documento já foi assinado")]);

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[("replaces_existing", "1"), ("num_sessoes", "2 sessões")]))
        .await
        .assert_redirect_to(format!("/patients/{}/agreements", patient.id));

    let [first, second] = <[PatientAgreement; 2]>::try_from(contracts(&patient).await?).expect("two vias");

    assert_eq!(first.superseded_by_id, Some(second.id));
    assert_eq!(second.version, 2);
    assert_eq!(
        second.form_data.expect("the figures")["num_sessoes"],
        json!("2 sessões")
    );

    Ok(())
}

#[laravel::test]
async fn generating_a_link_prepares_one_draft_and_reuses_its_link(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(format!("{}/draft", page_of(&patient)))
        .acting_as(&user)
        .form(figures())
        .await
        .assert_valid(&["patient_identity"])
        .assert_redirect();

    let mut edited = figures();
    edited[2] = ("valor_total", "1.500,00");

    app.post(format!("{}/draft", page_of(&patient)))
        .acting_as(&user)
        .form(edited)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Link gerado. Copie e envie para a paciente.");

    let [draft] = <[PatientAgreement; 1]>::try_from(contracts(&patient).await?).expect("one draft");

    assert!(!draft.is_signed());
    assert_eq!(draft.version, 1);
    assert_eq!(draft.storage_path, None);
    assert_eq!(
        draft.form_data.clone().expect("the figures")["valor_total"],
        json!("1.500,00")
    );

    let [issuance] = <[SigningLinkIssuance; 1]>::try_from(SigningLinkIssuance::query().get().await?).expect("one link");

    assert_eq!(issuance.document_type, "contrato-prestacao-servicos");
    assert_eq!(issuance.model_id, draft.id);
    assert_eq!(issuance.patient_id, Some(patient.id));

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("draft.id", draft.id)
        .equals("draft.issuance", issuance.ulid.to_string())
        .equals("draft.formData.valor_total", "1.500,00")
        .satisfies("preview", |html: String| html.contains("<strong>R$ 1.500,00</strong>"));

    Ok(())
}

#[laravel::test]
async fn a_patient_who_cannot_be_challenged_gets_no_link(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user }).await?;

    app.post(format!("{}/draft", page_of(&patient)))
        .acting_as(&user)
        .form(figures())
        .await
        .assert_invalid_messages(&[("patient_identity", "CPF e a data de nascimento")]);

    assert!(contracts(&patient).await?.is_empty());
    assert_eq!(SigningLinkIssuance::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = relaxed_app)]
async fn a_clinic_that_relaxed_the_challenge_still_gets_a_link(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user }).await?;

    app.post(format!("{}/draft", page_of(&patient)))
        .acting_as(&user)
        .form(figures())
        .await
        .assert_redirect();

    assert_eq!(SigningLinkIssuance::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn signing_at_the_counter_fills_in_the_prepared_draft(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(format!("{}/draft", page_of(&patient)))
        .acting_as(&user)
        .form(figures())
        .await
        .assert_redirect();

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_redirect_to(format!("/patients/{}/agreements", patient.id));

    let [contract] = <[PatientAgreement; 1]>::try_from(contracts(&patient).await?).expect("one contract");

    assert!(contract.is_signed());

    Ok(())
}

#[laravel::test]
async fn a_draft_prepared_over_a_signed_contract_replaces_it_once_signed(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_redirect();

    app.post(format!("{}/draft", page_of(&patient)))
        .acting_as(&user)
        .form(figures())
        .await
        .assert_redirect();

    let [signed, draft] = <[PatientAgreement; 2]>::try_from(contracts(&patient).await?).expect("two rows");
    assert_eq!(draft.version, 2);

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_redirect();

    let signed = PatientAgreement::find(signed.id).await?.expect("the first via");
    let draft = PatientAgreement::find(draft.id).await?.expect("the second via");

    assert!(draft.is_signed());
    assert_eq!(signed.superseded_by_id, Some(draft.id));

    let replaced = SignatureEvent::query()
        .filter(SignatureEvent::signable_id.eq(signed.id))
        .first()
        .await?
        .expect("the first evidence");
    let replacing = SignatureEvent::query()
        .filter(SignatureEvent::signable_id.eq(draft.id))
        .first()
        .await?
        .expect("the second evidence");

    assert_eq!(replacing.supersedes_id, Some(replaced.id));

    Ok(())
}

#[laravel::test]
async fn another_professionals_patient_is_not_found(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = Patient::factory().challengeable().create().await?;

    app.get(page_of(&patient)).acting_as(&user).await.assert_not_found();

    app.post(format!("{}/draft", page_of(&patient)))
        .acting_as(&user)
        .form(figures())
        .await
        .assert_not_found();

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_not_found();

    Ok(())
}
