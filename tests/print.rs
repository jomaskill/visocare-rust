use app::models::{
    Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureAgreement, ProcedureCategory, User,
};
use app::support::pdf::{PdfRenderer, RenderedDocument};
use app::support::storage::DOCUMENTS;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const SIGNATURE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

async fn patient_of(user: &User) -> laravel::Result<Patient> {
    create!(Patient::factory() { user: user, name: "Ana Souza Lima" }).await
}

async fn signed(patient: &Patient, kind: PatientAgreementType) -> laravel::Result<PatientAgreement> {
    create!(PatientAgreement::factory() {
        patient: patient,
        kind: kind,
        signature_data: SIGNATURE,
        signed_at: laravel::now(),
    })
    .await
}

/// A signed row whose PDF sits in the private bucket under its hash.
async fn archived(patient: &Patient, kind: PatientAgreementType, pdf: &str) -> laravel::Result<PatientAgreement> {
    let path = format!(
        "user_test/patients/{}/agreements/{}.pdf",
        patient.id,
        laravel::str::ulid()
    );

    storage::disk(DOCUMENTS)?.put(&path, pdf.as_bytes().to_vec()).await?;

    create!(PatientAgreement::factory() {
        patient: patient,
        kind: kind,
        form_data: json!({ "finalidades": {} }),
        signature_data: SIGNATURE,
        signed_at: laravel::now(),
        storage_disk: DOCUMENTS,
        storage_path: path.as_str(),
        document_sha256: hex::encode(Sha256::digest(pdf)),
    })
    .await
}

fn print(kind: &str, id: i64) -> String {
    format!("/print/{kind}/{id}")
}

fn only(pdf: &PdfRenderer) -> RenderedDocument {
    let rendered = pdf.rendered();
    assert_eq!(rendered.len(), 1, "exactly one render");

    rendered[0].clone()
}

/// What the real renderer would hand Chromium, so a template error fails here.
fn html(document: &RenderedDocument) -> String {
    laravel::prelude::view(&document.view, document.data.clone())
        .render()
        .expect("the document view renders")
        .into_string()
}

#[laravel::test]
async fn guests_are_sent_to_log_in(app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;

    app.get(print("anamnese", patient.id))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn an_unsigned_document_prints_as_a_blank_pdf(app: Application) -> laravel::Result<()> {
    let pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;

    app.get(print("image-authorization", patient.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header("cache-control", "private, no-store, max-age=0")
        .assert_header(
            "content-disposition",
            "inline; filename=\"autorizacao_imagem_ana-souza-lima.pdf\"",
        );

    let document = only(&pdf);
    assert_eq!(document.view, "agreements.patient.image-authorization");
    assert_eq!(document.data["agreement_layout"], json!("agreements.layout"));
    assert_eq!(document.data["blank_dates"], json!(true));
    assert_eq!(document.data["signature_data"], Value::Null);
    assert_eq!(document.data["regenerated_warning"], json!(false));
    assert!(html(&document).contains("Ana Souza Lima"));

    Ok(())
}

#[laravel::test]
async fn a_legacy_signed_document_reprints_with_its_signature(app: Application) -> laravel::Result<()> {
    let pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;
    signed(&patient, PatientAgreementType::ImageAuthorization).await?;

    app.get(print("image-authorization", patient.id))
        .acting_as(&user)
        .await
        .assert_ok();

    // Signed under the old blanket wording, so it reprints in that wording.
    let document = only(&pdf);
    assert_eq!(document.view, "agreements.patient.image-authorization-legacy");
    assert_eq!(document.data["signature_data"], json!(SIGNATURE));
    assert_eq!(document.data["blank_dates"], json!(false));
    assert_eq!(document.data["regenerated_warning"], json!(false));

    let html = html(&document);
    assert!(html.contains("Autorizo Somente Para que seja usada a minha imagem"));
    assert!(html.contains(SIGNATURE));

    Ok(())
}

#[laravel::test]
async fn blank_prints_a_signed_document_as_an_empty_form(app: Application) -> laravel::Result<()> {
    let pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;
    signed(&patient, PatientAgreementType::ImageAuthorization).await?;

    app.get(format!("{}?blank=1", print("image-authorization", patient.id)))
        .acting_as(&user)
        .await
        .assert_ok();

    let document = only(&pdf);
    assert_eq!(document.view, "agreements.patient.image-authorization");
    assert_eq!(document.data["signature_data"], Value::Null);
    assert_eq!(document.data["blank_dates"], json!(true));

    Ok(())
}

#[laravel::test]
async fn a_signed_anamnese_mirrors_the_digital_template_and_a_blank_one_is_filled_by_hand(
    app: Application,
) -> laravel::Result<()> {
    let pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;

    app.get(print("anamnese", patient.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_header(
            "content-disposition",
            "inline; filename=\"anamnese_ana-souza-lima.pdf\"",
        );

    let mut agreement = signed(&patient, PatientAgreementType::Anamnese).await?;
    update!(agreement {
        form_data: Some(
            json!({ "queixa_principal": "Rugas na testa", "tem_alergia": false, "doencas": { "Diabetes": true } })
        ),
    })
    .await?;

    app.get(print("anamnese", patient.id))
        .acting_as(&user)
        .await
        .assert_ok();

    let rendered = pdf.rendered();
    assert_eq!(rendered[0].view, "agreements.patient.anamnese-print");
    assert_eq!(rendered[0].data["signature_data"], Value::Null);
    assert!(html(&rendered[0]).contains("Doença frequente na família"));

    assert_eq!(rendered[1].view, "agreements.patient.anamnese");
    assert_eq!(rendered[1].data["signature_data"], json!(SIGNATURE));
    assert_eq!(
        rendered[1].data["form_data"]["queixa_principal"],
        json!("Rugas na testa")
    );

    Ok(())
}

#[laravel::test]
async fn the_hand_filled_anamnese_prints_answers_already_given(app: Application) -> laravel::Result<()> {
    let pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;
    let mut agreement = signed(&patient, PatientAgreementType::Anamnese).await?;
    update!(agreement {
        form_data: Some(
            json!({ "queixa_principal": "Rugas na testa", "tem_alergia": false, "doencas": { "Diabetes": true } })
        ),
    })
    .await?;

    app.get(format!("{}?blank=true", print("anamnese", patient.id)))
        .acting_as(&user)
        .await
        .assert_ok();

    let html = html(&only(&pdf));
    assert!(html.contains("Rugas na testa"));
    // "Não" for allergies and the Diabetes box; every other question is left open.
    assert_eq!(html.matches("&#9745;").count(), 2);

    Ok(())
}

#[laravel::test]
async fn a_signed_document_streams_its_archived_pdf(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;
    archived(
        &patient,
        PatientAgreementType::ImageAuthorization,
        "%PDF-1.4 documento arquivado",
    )
    .await?;

    let response = app.get(print("image-authorization", patient.id)).acting_as(&user).await;

    response
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header_contains("cache-control", "no-store")
        .assert_header(
            "content-disposition",
            "inline; filename=\"autorizacao_imagem_ana-souza-lima.pdf\"",
        );
    assert_eq!(response.text(), "%PDF-1.4 documento arquivado");
    assert!(pdf.rendered().is_empty());

    Ok(())
}

#[laravel::test]
async fn editing_the_patient_after_signing_does_not_change_the_reprint(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let mut patient = patient_of(&user).await?;
    let agreement = archived(
        &patient,
        PatientAgreementType::ContratoPrestacaoServicos,
        "%PDF-1.4 contrato",
    )
    .await?;

    let before = app
        .get(print("contrato-prestacao-servicos", patient.id))
        .acting_as(&user)
        .await
        .text();

    update!(patient {
        name: "Ana Souza Costa".to_owned(),
        cpf: Some("111.444.777-35".to_owned()),
    })
    .await?;

    let after = app
        .get(print("contrato-prestacao-servicos", patient.id))
        .acting_as(&user)
        .await
        .text();

    assert_eq!(after, before);
    assert_eq!(
        Some(hex::encode(Sha256::digest(after.as_bytes()))),
        agreement.document_sha256
    );

    Ok(())
}

#[laravel::test]
async fn a_missing_archive_reprints_with_a_regenerated_warning(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;
    let agreement = archived(&patient, PatientAgreementType::ImageAuthorization, "%PDF-1.4 perdido").await?;

    storage::disk(DOCUMENTS)?
        .delete(agreement.storage_path.as_deref().unwrap_or_default())
        .await?;

    let response = app.get(print("image-authorization", patient.id)).acting_as(&user).await;

    response.assert_ok();
    assert!(response.text().starts_with("%PDF"));

    let document = only(&pdf);
    assert_eq!(document.view, "agreements.patient.image-authorization");
    assert_eq!(document.data["signature_data"], json!(SIGNATURE));
    assert_eq!(document.data["regenerated_warning"], json!(true));

    Ok(())
}

#[laravel::test]
async fn a_superseded_version_prints_by_id(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;
    let mut first = archived(
        &patient,
        PatientAgreementType::ImageAuthorization,
        "%PDF-1.4 primeira via",
    )
    .await?;
    let mut second = archived(
        &patient,
        PatientAgreementType::ImageAuthorization,
        "%PDF-1.4 segunda via",
    )
    .await?;
    update!(second { version: 2 }).await?;
    update!(first {
        superseded_at: Some(laravel::now()),
        superseded_by_id: Some(second.id),
    })
    .await?;

    let current = app
        .get(print("image-authorization", patient.id))
        .acting_as(&user)
        .await
        .text();
    let older = app
        .get(format!(
            "{}?agreement={}",
            print("image-authorization", patient.id),
            first.id
        ))
        .acting_as(&user)
        .await
        .text();

    assert_eq!(current, "%PDF-1.4 segunda via");
    assert_eq!(older, "%PDF-1.4 primeira via");

    Ok(())
}

#[laravel::test]
async fn a_prepaid_contract_prints_by_id_but_never_another_patients(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;
    let other_patient = patient_of(&user).await?;
    let older = archived(
        &patient,
        PatientAgreementType::ContratoPagamentoAntecipado,
        "%PDF-1.4 toxina",
    )
    .await?;
    archived(
        &patient,
        PatientAgreementType::ContratoPagamentoAntecipado,
        "%PDF-1.4 preenchimento",
    )
    .await?;
    let foreign = archived(
        &other_patient,
        PatientAgreementType::ContratoPagamentoAntecipado,
        "%PDF-1.4 alheio",
    )
    .await?;
    let page = print("contrato-pagamento-antecipado", patient.id);

    let latest = app.get(&page).acting_as(&user).await.text();
    let chosen = app
        .get(format!("{page}?agreement={}", older.id))
        .acting_as(&user)
        .await
        .text();

    assert_eq!(latest, "%PDF-1.4 preenchimento");
    assert_eq!(chosen, "%PDF-1.4 toxina");

    app.get(format!("{page}?agreement={}", foreign.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn only_a_signed_prepaid_contract_carries_the_professionals_signature(app: Application) -> laravel::Result<()> {
    let pdf = app.swap(PdfRenderer::fake());
    let user = create!(User::factory() { signature_data: SIGNATURE }).await?;
    let patient = patient_of(&user).await?;

    app.get(format!("/print/contrato-pagamento-antecipado/{}?blank=1", patient.id))
        .acting_as(&user)
        .await
        .assert_ok();

    signed(&patient, PatientAgreementType::ContratoPagamentoAntecipado).await?;

    app.get(print("contrato-pagamento-antecipado", patient.id))
        .acting_as(&user)
        .await
        .assert_ok();

    let rendered = pdf.rendered();
    assert_eq!(rendered[0].view, "agreements.patient.contrato-pagamento-antecipado");
    assert_eq!(rendered[0].data["professional_signature"], Value::Null);
    assert_eq!(rendered[1].data["professional_signature"], json!(SIGNATURE));
    assert_eq!(rendered[1].data["signature_data"], json!(SIGNATURE));

    Ok(())
}

#[laravel::test]
async fn a_procedure_term_prints_signed_or_blank(app: Application) -> laravel::Result<()> {
    let pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
    })
    .await?;

    app.get(print("procedure", procedure.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_header(
            "content-disposition",
            "inline; filename=\"termo_toxina_botulinica_ana-souza-lima.pdf\"",
        );

    create!(ProcedureAgreement::factory() {
        procedure: &procedure,
        signature_data: SIGNATURE,
        signed_at: laravel::now(),
    })
    .await?;

    app.get(print("procedure", procedure.id))
        .acting_as(&user)
        .await
        .assert_ok();

    let rendered = pdf.rendered();
    assert_eq!(rendered[0].view, "agreements.procedure.toxina-botulinica");
    assert_eq!(rendered[0].data["signature_data"], Value::Null);
    assert_eq!(rendered[0].data["blank_dates"], json!(true));
    assert_eq!(rendered[1].data["signature_data"], json!(SIGNATURE));
    assert_eq!(
        rendered[1].data["procedure"]["date"],
        json!(procedure.procedure_date.strftime("%d/%m/%Y").to_string())
    );
    assert!(html(&rendered[1]).contains(&procedure.procedure_date.strftime("%d/%m/%Y").to_string()));

    Ok(())
}

#[laravel::test]
async fn a_signed_procedure_term_streams_its_archived_pdf(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
    })
    .await?;
    let path = "user_test/patients/test/agreements/termo.pdf";
    storage::disk(DOCUMENTS)?
        .put(path, b"%PDF-1.4 termo arquivado".to_vec())
        .await?;
    create!(ProcedureAgreement::factory() {
        procedure: &procedure,
        signature_data: SIGNATURE,
        signed_at: laravel::now(),
        storage_disk: DOCUMENTS,
        storage_path: path,
        document_sha256: hex::encode(Sha256::digest(b"%PDF-1.4 termo arquivado")),
    })
    .await?;

    let response = app.get(print("procedure", procedure.id)).acting_as(&user).await;

    response.assert_ok();
    assert_eq!(response.text(), "%PDF-1.4 termo arquivado");
    assert!(pdf.rendered().is_empty());

    Ok(())
}

#[laravel::test]
async fn a_procedure_without_a_term_is_not_found(app: Application) -> laravel::Result<()> {
    let _pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::Other,
    })
    .await?;

    app.get(print("procedure", procedure.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn another_professionals_documents_are_not_found(app: Application) -> laravel::Result<()> {
    let _pdf = app.swap(PdfRenderer::fake());
    let user = User::factory().create().await?;
    let stranger = patient_of(&User::factory().create().await?).await?;
    let procedure = create!(Procedure::factory() {
        patient: &stranger,
        category: ProcedureCategory::BotulinumToxin,
    })
    .await?;
    let archived_patient = create!(Patient::factory() { user: &user, deleted_at: laravel::now() }).await?;

    for page in [
        print("image-authorization", stranger.id),
        print("procedure", procedure.id),
        print("anamnese", archived_patient.id),
        print("receita", stranger.id),
        "/print/anamnese/abc".to_owned(),
    ] {
        app.get(page).acting_as(&user).await.assert_not_found();
    }

    Ok(())
}
