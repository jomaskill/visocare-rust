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
const KIND: PatientAgreementType = PatientAgreementType::DesistenciaInterrupcao;

fn page_of(patient: &Patient) -> String {
    format!("/patients/{}/agreements/desistencia-interrupcao", patient.id)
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

fn withdrawal<'a>() -> Vec<(&'a str, &'a str)> {
    vec![
        ("tipo", "desistencia"),
        ("tratamento", "Preenchimento facial"),
        ("valor_devolucao", "500,00"),
        ("via_devolucao", "PIX"),
    ]
}

/// The term with every in-clinic requirement met, plus `extra` on top.
fn signed_form<'a>(term: Vec<(&'a str, &'a str)>, extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut fields = term;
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

async fn terms(patient: &Patient) -> laravel::Result<Vec<PatientAgreement>> {
    PatientAgreement::query()
        .filter(PatientAgreement::patient_id.eq(patient.id))
        .order_by(PatientAgreement::id.asc())
        .get()
        .await
}

#[laravel::test]
async fn the_page_previews_the_withdrawal_term(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user, name: "Ana Costa" }).await?;

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("patients/agreements/Desistencia")
        .equals("patient.name", "Ana Costa")
        .equals("signedAt", Value::Null)
        .equals("draft", Value::Null)
        .equals("printUrl", format!("/print/desistencia-interrupcao/{}", patient.id))
        .satisfies("preview", |html: String| {
            html.contains("agreement-document-preview contract")
                && html.contains("Termo de Desistência de Tratamento")
                && html.contains("portador(a) do RG/CPF nº 529.982.247-25")
                && html.contains("<strong>Dra. Emily Souza</strong>")
                && html.contains("Tratamento: <strong>________________________________</strong>")
                && !html.contains("Testemunha")
        });

    Ok(())
}

#[laravel::test]
async fn the_preview_follows_the_term_as_it_is_typed(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.get(format!(
        "{}?tipo=desistencia&tratamento=Preenchimento%20facial&valor_devolucao=500%2C00&via_devolucao=PIX",
        page_of(&patient)
    ))
    .acting_as(&user)
    .await
    .assert_inertia()
    .satisfies("preview", |html: String| {
        html.contains("Devolução dos Honorários")
            && html.contains("<strong>R$ 500,00</strong>")
            && html.contains("<strong>PIX</strong>")
            && html.contains("Tratamento: <strong>Preenchimento facial</strong>")
            && !html.contains("Testemunha")
    });

    app.get(format!("{}?tipo=interrupcao&tratamento=Toxina", page_of(&patient)))
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("preview", |html: String| {
            html.contains("Termo de <span style=\"color:#8B2020\">Interrupção</span> de Tratamento Estético")
                && html.contains("<strong>Tratamento: Toxina</strong>")
                && html.contains("Artigo 3º Inciso V do Código de Ética")
                && !html.contains("Devolução dos Honorários")
        });

    Ok(())
}

#[laravel::test]
async fn a_withdrawal_states_the_refund(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form([("tipo", "desistencia"), ("signature_data", SIGNATURE)])
        .await
        .assert_invalid(&["tratamento", "valor_devolucao", "via_devolucao"]);

    app.post(page_of(&patient))
        .acting_as(&user)
        .form([("tipo", "interrupcao"), ("signature_data", SIGNATURE)])
        .await
        .assert_invalid(&["tratamento"])
        .assert_valid(&["valor_devolucao", "via_devolucao"]);

    app.post(page_of(&patient))
        .acting_as(&user)
        .form([("tipo", "cancelamento"), ("tratamento", "Toxina")])
        .await
        .assert_invalid(&["tipo"]);

    Ok(())
}

#[laravel::test]
async fn signing_stores_the_masked_refund_amount_verbatim(app: Application) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user, name: "Ana Costa" }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(withdrawal(), &[("valor_devolucao", "750,50")]))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("patients/Agreements")
        .flash("toast", "Termo assinado com sucesso!");

    let [term] = <[PatientAgreement; 1]>::try_from(terms(&patient).await?).expect("one term");

    assert_eq!(term.kind, KIND);
    assert!(term.is_signed());
    assert_eq!(term.version, 1);
    assert_eq!(
        term.form_data,
        Some(json!({
            "tipo": "desistencia",
            "tratamento": "Preenchimento facial",
            "valor_devolucao": "750,50",
            "via_devolucao": "PIX",
        }))
    );

    let rendered = pdf.rendered();
    assert_eq!(rendered.len(), 1);
    assert_eq!(rendered[0].view, "agreements.patient.desistencia-interrupcao");

    let path = term.storage_path.clone().expect("an archived PDF");
    assert!(path.contains("desistencia_interrupcao_"));
    assert!(documents.exists(&path).await?);

    let event = SignatureEvent::query()
        .filter(SignatureEvent::signable_id.eq(term.id))
        .first()
        .await?
        .expect("the evidence");

    assert_eq!(event.document_type, "desistencia_interrupcao");
    assert_eq!(event.signer_role, SignerRole::Patient);
    assert_eq!(event.signer_name, "Ana Costa");

    Ok(())
}

#[laravel::test]
async fn an_interruption_needs_no_cpf_or_refund(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(
            vec![("tipo", "interrupcao"), ("tratamento", "Toxina")],
            &[],
        ))
        .await
        .assert_redirect_to(format!("/patients/{}/agreements", patient.id));

    let [term] = <[PatientAgreement; 1]>::try_from(terms(&patient).await?).expect("one term");

    assert_eq!(
        term.form_data,
        Some(json!({
            "tipo": "interrupcao",
            "tratamento": "Toxina",
            "valor_devolucao": "",
            "via_devolucao": "",
        }))
    );

    Ok(())
}

#[laravel::test]
async fn a_signed_term_is_replaced_only_by_a_new_via(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().with_contract_data() { user: &user }).await?;

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(withdrawal(), &[]))
        .await
        .assert_redirect();

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("signedAt", |signed_at: String| signed_at.contains(" às "));

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(withdrawal(), &[]))
        .await
        .assert_invalid_messages(&[("signature_data", "Este documento já foi assinado")]);

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(
            withdrawal(),
            &[("replaces_existing", "1"), ("via_devolucao", "Transferência")],
        ))
        .await
        .assert_redirect_to(format!("/patients/{}/agreements", patient.id));

    let [first, second] = <[PatientAgreement; 2]>::try_from(terms(&patient).await?).expect("two vias");

    assert_eq!(first.superseded_by_id, Some(second.id));
    assert_eq!(second.version, 2);
    assert_eq!(
        second.form_data.expect("the term")["via_devolucao"],
        json!("Transferência")
    );

    Ok(())
}

#[laravel::test]
async fn generating_a_link_prepares_one_draft_and_reuses_its_link(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(format!("{}/draft", page_of(&patient)))
        .acting_as(&user)
        .form(withdrawal())
        .await
        .assert_valid(&["patient_identity"])
        .assert_redirect();

    let mut edited = withdrawal();
    edited[2] = ("valor_devolucao", "650,00");

    app.post(format!("{}/draft", page_of(&patient)))
        .acting_as(&user)
        .form(edited)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Link gerado. Copie e envie para a paciente.");

    let [draft] = <[PatientAgreement; 1]>::try_from(terms(&patient).await?).expect("one draft");

    assert!(!draft.is_signed());
    assert_eq!(draft.kind, KIND);
    assert_eq!(draft.version, 1);
    assert_eq!(
        draft.form_data.clone().expect("the term")["valor_devolucao"],
        json!("650,00")
    );

    let [issuance] = <[SigningLinkIssuance; 1]>::try_from(SigningLinkIssuance::query().get().await?).expect("one link");

    assert_eq!(issuance.document_type, "desistencia-interrupcao");
    assert_eq!(issuance.model_id, draft.id);

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("draft.id", draft.id)
        .equals("draft.issuance", issuance.ulid.to_string())
        .equals("draft.formData.tipo", "desistencia")
        .satisfies("preview", |html: String| html.contains("<strong>R$ 650,00</strong>"));

    Ok(())
}

#[laravel::test]
async fn the_link_needs_the_same_term_as_signing(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(format!("{}/draft", page_of(&patient)))
        .acting_as(&user)
        .form([("tipo", "desistencia"), ("tratamento", "Toxina")])
        .await
        .assert_invalid(&["valor_devolucao", "via_devolucao"]);

    assert!(terms(&patient).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_patient_who_cannot_be_challenged_gets_no_link(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(format!("{}/draft", page_of(&patient)))
        .acting_as(&user)
        .form(withdrawal())
        .await
        .assert_invalid_messages(&[("patient_identity", "CPF e a data de nascimento")]);

    assert!(terms(&patient).await?.is_empty());
    assert_eq!(SigningLinkIssuance::query().count().await?, 0);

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
        .form(withdrawal())
        .await
        .assert_redirect();

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(withdrawal(), &[]))
        .await
        .assert_redirect_to(format!("/patients/{}/agreements", patient.id));

    let [term] = <[PatientAgreement; 1]>::try_from(terms(&patient).await?).expect("one term");

    assert!(term.is_signed());

    Ok(())
}

#[laravel::test]
async fn another_professionals_patient_is_not_found(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = Patient::factory().challengeable().create().await?;

    app.get(page_of(&patient)).acting_as(&user).await.assert_not_found();

    app.post(format!("{}/draft", page_of(&patient)))
        .acting_as(&user)
        .form(withdrawal())
        .await
        .assert_not_found();

    app.post(page_of(&patient))
        .acting_as(&user)
        .form(signed_form(withdrawal(), &[]))
        .await
        .assert_not_found();

    Ok(())
}
