use app::models::{Patient, Procedure, ProcedureAgreement, ProcedureCategory, ProfessionalCouncil, User};
use app::support::chromium::{self, ChromiumSettings};
use app::support::pdf::{PdfRenderer, RenderedDocument};
use app::support::signatures::professional_terms;
use app::support::storage::DOCUMENTS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;
use sha2::{Digest, Sha256};

/// A real 1x1 PNG, so Chromium has an image to print.
const SIGNATURE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

const IN_CLINIC: [(&str, &str); 3] = [
    ("signature_data", SIGNATURE),
    ("accepted_electronic_terms", "1"),
    ("identity_attested", "1"),
];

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

async fn marked_procedure(user: &User, category: ProcedureCategory) -> laravel::Result<Procedure> {
    let patient = create!(Patient::factory().challengeable() { user: user, name: "Maria Silva" }).await?;

    create!(Procedure::factory() {
        patient: &patient,
        category: category,
        markers: json!([
            { "id": "a1", "type": "arrow", "x1": 10, "y1": 20, "x2": 50, "y2": 60, "color": "#4a90d9", "width": 2 },
            { "id": "b1", "type": "badge", "x": 30, "y": 30 },
            { "id": "t1", "type": "text", "x": 60, "y": 40, "text": "2 ml", "color": "#3F3333" },
        ]),
    })
    .await
}

fn form<'a>(fields: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    fields.iter().chain(IN_CLINIC.iter()).copied().collect()
}

/// What the signing flow handed the renderer, rendered as Chromium would be
/// given it: the document on its layout, and the footer.
fn printed(document: &RenderedDocument) -> laravel::Result<(String, String)> {
    let body = view(&document.view, document.data.clone()).render()?.into_string();
    let footer = view("agreements.footer", document.data.clone()).render()?.into_string();

    Ok((body, footer))
}

fn assert_signed_layout(body: &str, footer: &str, patient: &str) {
    assert!(
        body.starts_with("<!DOCTYPE html>"),
        "the document is on the signed layout"
    );
    assert!(body.contains("@page :first"));
    assert!(body.contains(patient));
    assert!(body.contains(SIGNATURE));
    assert!(body.contains("Trilha de Auditoria"));
    assert!(body.contains("/verificar/"));
    assert!(!body.contains("footer-inner"));
    assert!(footer.contains("Gerado por Dra. Emily Souza"));
    assert!(footer.contains("MG-069427"));
}

#[laravel::test]
async fn every_patient_document_prints_on_the_signed_layout(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user, name: "Ana Costa" }).await?;
    let base = format!("/patients/{}/agreements", patient.id);

    app.post(format!("{base}/image-authorization"))
        .acting_as(&user)
        .form(form(&[
            ("identification", "sem_identificacao"),
            ("prazo_tipo", "revogacao"),
            ("allows_ensino", "1"),
        ]))
        .await
        .assert_redirect();

    let mut anamnese = vec![("queixa_principal", "Dor local")];
    anamnese.extend(
        [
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
        ]
        .map(|question| (question, "0")),
    );
    app.post(format!("{base}/anamnese"))
        .acting_as(&user)
        .form(form(&anamnese))
        .await
        .assert_redirect();

    app.post(format!("{base}/contrato-servicos"))
        .acting_as(&user)
        .form(form(&[
            ("procedimentos", "Toxina botulínica"),
            ("num_sessoes", "1 sessão"),
            ("valor_total", "1.200,00"),
            ("forma_pagamento", "Cartão de crédito"),
        ]))
        .await
        .assert_redirect();

    let rendered = pdf.rendered();
    let views: Vec<&str> = rendered.iter().map(|document| document.view.as_str()).collect();
    assert_eq!(
        views,
        [
            "agreements.patient.image-authorization",
            "agreements.patient.anamnese",
            "agreements.patient.contrato-prestacao-servicos",
        ]
    );

    for document in &rendered {
        let (body, footer) = printed(document)?;
        assert_signed_layout(&body, &footer, "Ana Costa");
    }

    let (authorization, _) = printed(&rendered[0])?;
    assert!(authorization.contains("Assinatura do paciente ou responsável legal"));

    let (anamnese, _) = printed(&rendered[1])?;
    assert!(anamnese.contains("Dor local"));

    let (contract, _) = printed(&rendered[2])?;
    assert!(
        contract.contains("<body class=\"contract\">"),
        "a contract prints at 12pt"
    );
    assert!(contract.contains("1.200,00"));

    Ok(())
}

#[laravel::test]
async fn every_procedure_term_prints_on_the_signed_layout_with_its_marking(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;

    for category in ProcedureCategory::ALL {
        if category == ProcedureCategory::Other {
            continue;
        }

        let procedure = marked_procedure(&user, category).await?;

        app.post(format!("/procedures/{}/agreement", procedure.id))
            .acting_as(&user)
            .form(form(&[]))
            .await
            .assert_redirect();

        let rendered = pdf.rendered();
        let document = rendered.last().expect("a render");
        let (body, footer) = printed(document)?;

        assert_signed_layout(&body, &footer, "Maria Silva");
        assert!(body.contains(category.label()), "{category:?}");
        assert!(body.contains("Marcação do Procedimento"), "{category:?}");
        assert!(body.contains("<polygon"), "{category:?}");
        assert!(footer.contains(&format!("Procedimento #{}", procedure.id)));
    }

    Ok(())
}

/// Prints through a real Chromium, so it runs only where one is installed.
#[laravel::test]
async fn a_signed_term_is_archived_as_the_pdf_chromium_printed(app: Application) -> laravel::Result<()> {
    let settings = laravel::config().section::<ChromiumSettings>().clone();
    if chromium::executable(&settings).is_none() {
        eprintln!("skipped: no Chromium or Chrome binary found (set CHROMIUM_PATH to run it)");
        return Ok(());
    }

    let documents = storage::fake(DOCUMENTS)?;
    let user = professional().await?;
    let procedure = marked_procedure(&user, ProcedureCategory::LipsFilling).await?;

    app.post(format!("/procedures/{}/agreement", procedure.id))
        .acting_as(&user)
        .form(form(&[]))
        .await
        .assert_redirect();

    let agreement = ProcedureAgreement::query()
        .filter(ProcedureAgreement::procedure_id.eq(procedure.id))
        .first()
        .await?
        .expect("the signed term");
    let path = agreement.storage_path.clone().expect("an archived PDF");
    let bytes = documents.get(&path).await?;

    assert!(bytes.starts_with(b"%PDF-"));
    assert!(!bytes.windows(b"fake".len()).any(|window| window == b"fake"));
    assert_eq!(agreement.document_sha256, Some(hex::encode(Sha256::digest(&bytes))));

    Ok(())
}
