use app::models::{
    Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureAgreement, ProcedureCategory, User,
};
use app::support::storage::DOCUMENTS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::{Value, json};

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

fn hub_of(patient: &Patient) -> String {
    format!("/patients/{}/agreements", patient.id)
}

#[laravel::test]
async fn the_hub_lists_patient_terms_then_procedure_terms_then_clinic_contracts(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Souza" }).await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
        signed_at: at("2026-03-12T15:00:00Z"),
    })
    .await?;

    let id = patient.id;

    app.get(hub_of(&patient))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("patients/Agreements")
        .equals("patient.name", "Ana Souza")
        .has_count("patientTerms", 2)
        .equals("patientTerms.0.title", "Anamnese")
        .equals("patientTerms.0.signed", true)
        .equals("patientTerms.0.status", "Assinada")
        .equals("patientTerms.0.note", "Assinada em 12 de mar de 2026")
        .equals("patientTerms.0.href", format!("/patients/{id}/agreements/anamnese"))
        .equals("patientTerms.0.printUrl", format!("/print/anamnese/{id}"))
        .equals("patientTerms.1.title", "Autorização de Uso de Imagem")
        .equals("patientTerms.1.status", "Pendente")
        .equals("patientTerms.1.note", "Toque para preencher")
        .equals(
            "patientTerms.1.href",
            format!("/patients/{id}/agreements/image-authorization"),
        )
        .equals("patientTerms.1.fillHref", Value::Null)
        .has_count("procedures", 0)
        .has_count("clinicContracts", 2)
        .equals("clinicContracts.0.title", "Contrato de Prestação de Serviços")
        .equals(
            "clinicContracts.0.href",
            format!("/patients/{id}/agreements/contrato-servicos"),
        )
        .equals(
            "clinicContracts.0.fillHref",
            format!("/patients/{id}/agreements/contrato-servicos"),
        )
        .equals("clinicContracts.1.title", "Desistência / Interrupção de Tratamento")
        .equals("prepaidContracts.summary", "Execução após a quitação integral")
        .equals(
            "prepaidContracts.blankPrintUrl",
            format!("/print/contrato-pagamento-antecipado/{id}?blank=1"),
        )
        .has_count("prepaidContracts.contracts", 0)
        .has_count("superseded", 0);

    Ok(())
}

#[laravel::test]
async fn a_prepared_contract_draft_is_not_offered_for_filling_again(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPrestacaoServicos,
    })
    .await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::DesistenciaInterrupcao,
        signed_at: at("2026-05-02T12:00:00Z"),
    })
    .await?;

    app.get(hub_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("clinicContracts.0.status", "Pendente")
        .equals("clinicContracts.0.fillHref", Value::Null)
        .equals("clinicContracts.1.status", "Assinado")
        .equals("clinicContracts.1.note", "Assinado em 02 de mai de 2026")
        .equals("clinicContracts.1.fillHref", Value::Null);

    Ok(())
}

#[laravel::test]
async fn each_procedure_with_a_consent_term_gets_a_row_newest_first(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let older = create!(Procedure::factory() {
        patient: &patient,
        title: "Botox",
        category: ProcedureCategory::BotulinumToxin,
        procedure_date: civil::date(2026, 1, 5),
    })
    .await?;
    let newer = create!(Procedure::factory() {
        patient: &patient,
        title: "Lábios",
        category: ProcedureCategory::LipsFilling,
        procedure_date: civil::date(2026, 4, 20),
    })
    .await?;
    create!(Procedure::factory() { patient: &patient, category: ProcedureCategory::Other }).await?;
    create!(ProcedureAgreement::factory() {
        procedure: &older,
        signed_at: at("2026-01-05T14:00:00Z"),
    })
    .await?;

    app.get(hub_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("procedures", 2)
        .equals("procedures.0.id", newer.id)
        .equals("procedures.0.category", "lips_filling")
        .equals("procedures.0.categoryLabel", "Preenchimento Labial")
        .equals("procedures.0.status", "Pendente")
        .equals("procedures.0.note", "20 de abr de 2026")
        .equals("procedures.0.href", format!("/procedures/{}/agreement", newer.id))
        .equals("procedures.1.title", "Botox")
        .equals("procedures.1.status", "Assinado")
        .equals("procedures.1.note", "05 de jan de 2026 · Assinado em 05 de jan de 2026")
        .equals("procedures.1.printUrl", format!("/print/procedure/{}", older.id));

    Ok(())
}

#[laravel::test]
async fn prepaid_contracts_sit_under_one_heading_each_with_its_own_row(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let signed = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
        form_data: json!({ "procedimento": "Bioestimulador de colágeno", "valor_total": "2.400,00", "num_parcelas": 3 }),
        signed_at: at("2026-02-10T12:00:00Z"),
    })
    .await?;
    let draft = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
        form_data: json!({
            "procedimento": "Preenchimento labial",
            "valor_total": "1.200,00",
            "parcelas": [{ "valor": "600,00" }, { "valor": "600,00" }],
        }),
    })
    .await?;

    app.get(hub_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("prepaidContracts.summary", "2 contratos · execução após a quitação")
        .has_count("prepaidContracts.contracts", 2)
        .equals("prepaidContracts.contracts.0.id", draft.id)
        .equals("prepaidContracts.contracts.0.procedure", "Preenchimento labial")
        .equals("prepaidContracts.contracts.0.summary", "R$ 1.200,00 em 2x")
        .equals("prepaidContracts.contracts.0.signed", false)
        .equals(
            "prepaidContracts.contracts.0.printUrl",
            format!(
                "/print/contrato-pagamento-antecipado/{}?agreement={}",
                patient.id, draft.id
            ),
        )
        .equals("prepaidContracts.contracts.1.id", signed.id)
        .equals(
            "prepaidContracts.contracts.1.summary",
            "R$ 2.400,00 em 3x · assinado em 10 de fev de 2026",
        )
        .equals("prepaidContracts.contracts.1.status", "Assinado");

    Ok(())
}

#[laravel::test]
async fn superseded_versions_stay_on_record_and_printable(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let previous = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
        version: 1,
        signed_at: at("2026-01-15T12:00:00Z"),
        superseded_at: at("2026-03-01T12:00:00Z"),
    })
    .await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
        version: 2,
        signed_at: at("2026-03-01T12:00:00Z"),
    })
    .await?;

    app.get(hub_of(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("patientTerms.0.note", "Assinada em 01 de mar de 2026")
        .has_count("superseded", 1)
        .equals("superseded.0.title", "Anamnese")
        .equals(
            "superseded.0.note",
            "Via 1 · assinada em 15 de jan de 2026 · substituída em 01 de mar de 2026",
        )
        .equals(
            "superseded.0.printUrl",
            format!("/print/anamnese/{}?agreement={}", patient.id, previous.id),
        );

    Ok(())
}

#[laravel::test]
async fn another_professionals_or_archived_patients_are_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let someone_elses = Patient::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;

    for patient in [someone_elses, archived] {
        app.get(hub_of(&patient)).acting_as(&user).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;

    app.get(hub_of(&patient)).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn an_unsigned_prepaid_contract_can_be_deleted_with_its_draft(app: Application) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let contract = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
        storage_disk: DOCUMENTS,
        storage_path: "user_1/patients/ana/agreements/contrato.pdf",
    })
    .await?;
    storage::disk(DOCUMENTS)?
        .put("user_1/patients/ana/agreements/contrato.pdf", "%PDF")
        .await?;

    app.delete(format!("{}/{}", hub_of(&patient), contract.id))
        .acting_as(&user)
        .from(&hub_of(&patient))
        .await
        .assert_redirect_to(hub_of(&patient));

    assert!(PatientAgreement::find(contract.id).await?.is_none());
    documents
        .assert_missing("user_1/patients/ana/agreements/contrato.pdf")
        .await;

    Ok(())
}

#[laravel::test]
async fn signed_contracts_and_other_documents_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let signed = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
        signed_at: laravel::now(),
    })
    .await?;
    let anamnese = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
    })
    .await?;

    for agreement in [&signed, &anamnese] {
        app.delete(format!("{}/{}", hub_of(&patient), agreement.id))
            .acting_as(&user)
            .await
            .assert_forbidden();
    }

    let someone_elses = create!(PatientAgreement::factory() {
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
    })
    .await?;
    let other_patient = Patient::find(someone_elses.patient_id).await?.expect("the patient");

    app.delete(format!("{}/{}", hub_of(&other_patient), someone_elses.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    assert_eq!(PatientAgreement::query().count().await?, 3);

    Ok(())
}
