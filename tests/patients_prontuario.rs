use app::http::handlers::patients::prontuario;
use app::models::{
    Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureCategory, ProcedureReturn,
    ProfessionalCouncil, User,
};
use app::support::chromium::{self, ChromiumSettings};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;
use serde_json::json;

const SIGNATURE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

fn page_of(patient: &Patient) -> String {
    format!("/patients/{}/prontuario", patient.id)
}

fn pdf_of(patient: &Patient, procedures: &[&Procedure]) -> String {
    let query: Vec<String> = procedures
        .iter()
        .map(|procedure| format!("procedures[]={}", procedure.id))
        .collect();

    format!("/patients/{}/prontuario/pdf?{}", patient.id, query.join("&"))
}

async fn professional() -> laravel::Result<User> {
    create!(User::factory() {
        name: "Emily Souza",
        title: "Dra.",
        council: ProfessionalCouncil::Cro,
        council_registration: "MG-069427",
        signature_data: SIGNATURE,
    })
    .await
}

async fn anamnese_for(patient: &Patient) -> laravel::Result<PatientAgreement> {
    create!(PatientAgreement::factory() {
        patient: patient,
        kind: PatientAgreementType::Anamnese,
        signed_at: laravel::now(),
        form_data: json!({
            "queixa_principal": "Rugas na testa",
            "em_tratamento_medico": false,
            "bom_estado_saude": true,
            "usa_medicamento": true,
            "qual_medicamento": "Losartana",
            "tomou_anestesico": true,
            "reacao_anestesico": false,
            "tem_alergia": false,
            "qual_alergia": "Dipirona",
            "doencas": { "Diabetes": true, "Hepatite": false, "Problema de pressão": true },
            "doenca_familia": "Avó com diabetes",
            "gravida_amamentando": false,
            "equipamento_especial": "",
            "visits": [
                { "date": "10/03", "value": "R$ 900" },
                { "date": "", "value": "" },
                { "date": "", "value": "Retoque" },
            ],
        }),
    })
    .await
}

#[laravel::test]
async fn the_page_lists_the_procedures_newest_first(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Maria Silva" }).await?;
    let older = create!(Procedure::factory() {
        patient: &patient,
        title: "Toxina na testa",
        category: ProcedureCategory::BotulinumToxin,
        procedure_date: civil::date(2026, 3, 12),
    })
    .await?;
    create!(ProcedureReturn::factory() { procedure: &older, return_date: civil::date(2026, 3, 27) }).await?;
    create!(ProcedureReturn::factory() { procedure: &older, return_date: civil::date(2026, 4, 10) }).await?;
    create!(Procedure::factory() {
        patient: &patient,
        title: "Preenchimento labial",
        category: ProcedureCategory::LipsFilling,
        procedure_date: civil::date(2026, 5, 2),
    })
    .await?;
    Procedure::factory().create().await?;

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("patients/Prontuario")
        .equals("patient.name", "Maria Silva")
        .has_count("procedures", 2)
        .equals("procedures.0.title", "Preenchimento labial")
        .equals("procedures.0.category", "lips_filling")
        .equals("procedures.0.returns", 0)
        .equals("procedures.1.title", "Toxina na testa")
        .equals("procedures.1.categoryLabel", "Toxina Botulínica")
        .equals("procedures.1.date", "12 de mar de 2026")
        .equals("procedures.1.returns", 2)
        .equals("hasAnamnese", false)
        .equals("hasSignature", true);

    anamnese_for(&patient).await?;

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("hasAnamnese", true);

    Ok(())
}

#[laravel::test]
async fn the_page_warns_when_the_professional_has_no_signature(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    create!(PatientAgreement::factory() { patient: &patient, form_data: json!({}) }).await?;

    app.get(page_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("hasAnamnese", false)
        .equals("hasSignature", false);

    Ok(())
}

#[laravel::test]
async fn another_professionals_or_archived_patients_are_not_found(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let someone_elses = Patient::factory().create().await?;
    let their_procedure = create!(Procedure::factory() { patient: &someone_elses }).await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;

    app.get(page_of(&someone_elses))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.get(pdf_of(&someone_elses, &[&their_procedure]))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.get(page_of(&archived)).acting_as(&user).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;

    app.get(page_of(&patient)).await.assert_redirect_to("/login");
    app.get(pdf_of(&patient, &[])).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn at_least_one_procedure_must_be_picked(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.get(pdf_of(&patient, &[]))
        .acting_as(&user)
        .from(&page_of(&patient))
        .await
        .assert_redirect_back_with_errors(&["procedures"]);

    Ok(())
}

#[laravel::test]
async fn the_document_prints_the_anamnese_procedures_and_signature(_app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() {
        user: &user,
        name: "Maria da Conceição",
        cpf: "12345678909",
        phone: "(31) 99999-0000",
    })
    .await?;
    anamnese_for(&patient).await?;

    let later = create!(Procedure::factory() {
        patient: &patient,
        title: "Preenchimento labial",
        category: ProcedureCategory::LipsFilling,
        procedure_date: civil::date(2026, 5, 2),
        price: 150000,
        description: "1ml de ácido hialurônico",
    })
    .await?;
    let earlier = create!(Procedure::factory() {
        patient: &patient,
        title: "Toxina na testa",
        category: ProcedureCategory::BotulinumToxin,
        procedure_date: civil::date(2026, 3, 12),
        face_drawing_data: SIGNATURE,
    })
    .await?;
    create!(ProcedureReturn::factory() {
        procedure: &earlier,
        return_date: civil::date(2026, 3, 27),
        notes: "Retoque na glabela",
    })
    .await?;
    create!(Procedure::factory() { patient: &patient, title: "Peeling químico" }).await?;
    let someone_elses = create!(Procedure::factory() { title: "Procedimento alheio" }).await?;

    let generated_at = "2026-12-07T15:30:00Z".parse()?;
    let document =
        prontuario::document(&patient, &[later.id, earlier.id, someone_elses.id], &user, generated_at).await?;
    let html = document.body;

    assert!(html.contains("@page :first"), "the shared page geometry is included");
    assert!(html.contains("Maria da Conceição"));
    assert!(html.contains("CPF: 12345678909"));
    assert!(html.contains("Tel: (31) 99999-0000"));
    assert!(html.contains("07/12/2026 12:30"), "issued on Brasília time");
    assert!(html.contains("Documento gerado em 07 de dezembro de 2026"));
    assert!(html.contains("Dra. Emily Souza"));
    assert!(html.contains("CRO MG-069427"));

    assert!(html.contains("Anamnese — Questionário de Saúde"));
    assert!(html.contains("Rugas na testa"));
    assert!(html.contains("— Losartana"));
    assert!(!html.contains("Dipirona"), "an allergy only follows a yes");
    assert!(html.contains("Diabetes, Problema de pressão"));
    assert!(html.contains("Avó com diabetes"));
    assert!(!html.contains("16) Equipamento especial"));
    assert!(html.contains("<th>10/03</th>"));
    assert!(html.contains("<td>Retoque</td>"));
    assert_eq!(html.matches("<th>").count(), 2, "blank visit slots are left out");

    assert!(html.contains("Procedimentos Realizados"));
    assert!(!html.contains("Peeling químico"));
    assert!(!html.contains("Procedimento alheio"));
    let earlier_at = html.find("Toxina na testa").expect("the earlier procedure");
    let later_at = html.find("Preenchimento labial").expect("the later procedure");
    assert!(earlier_at < later_at, "oldest procedure first");
    assert!(html.contains("12 de mar de 2026"));
    assert!(html.contains("R$ 1.500,00"));
    assert!(html.contains("1ml de ácido hialurônico"));
    assert!(html.contains("Marcação do Procedimento"));
    assert!(html.contains("Retornos (1)"));
    assert!(html.contains("27 de mar de 2026"));
    assert!(html.contains("Retoque na glabela"));
    assert!(html.contains(&format!("src=\"{SIGNATURE}\"")));
    assert!(html.contains("Profissional Responsável"));
    assert!(
        !html.contains("footer-inner"),
        "the footer is printed from its own template"
    );

    assert!(document.footer.contains("VISO Care — Prontuário"));
    assert!(document.footer.contains("Gerado por: Dra. Emily Souza"));
    assert!(document.footer.contains("07/12/2026 12:30"));

    Ok(())
}

#[laravel::test]
async fn a_patient_without_anamnese_prints_only_the_procedures(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;

    let html = prontuario::document(&patient, &[procedure.id], &user, laravel::now().timestamp())
        .await?
        .body;

    assert!(!html.contains("Anamnese — Questionário de Saúde"));
    assert!(html.contains("Procedimentos Realizados"));
    assert!(!html.contains("Assinatura profissional\""));
    assert!(!html.contains("Registro profissional"));

    Ok(())
}

/// Prints through a real Chromium, so it runs only where one is installed.
#[laravel::test]
async fn the_prontuario_downloads_as_a_pdf(app: Application) -> laravel::Result<()> {
    let settings = laravel::config().section::<ChromiumSettings>().clone();
    if chromium::executable(&settings).is_none() {
        eprintln!("skipped: no Chromium or Chrome binary found (set CHROMIUM_PATH to run it)");
        return Ok(());
    }

    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Maria da Conceição" }).await?;
    anamnese_for(&patient).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;

    let response = app.get(pdf_of(&patient, &[&procedure])).acting_as(&user).await;

    response
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header_contains("content-disposition", "attachment")
        .assert_header_contains("content-disposition", "prontuario_maria-da-conceicao_")
        .assert_header_contains("cache-control", "no-store");
    assert!(response.text().starts_with("%PDF-"));

    Ok(())
}
