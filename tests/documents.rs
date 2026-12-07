use app::models::{
    Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureAgreement, ProcedureCategory, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::{Value, json};

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

/// Anamnese and image authorization both signed, nothing else on file: the
/// baseline "Em dia" patient.
async fn in_good_standing(user: &User, name: &str) -> laravel::Result<Patient> {
    let patient = create!(Patient::factory() { user: user, name: name }).await?;

    for kind in [PatientAgreementType::Anamnese, PatientAgreementType::ImageAuthorization] {
        create!(PatientAgreement::factory() {
            patient: &patient,
            kind: kind,
            signed_at: at("2026-03-12T15:00:00Z"),
        })
        .await?;
    }

    Ok(patient)
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) {
    app.get("/documents").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn only_the_professionals_active_patients_are_listed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Patient::factory() { user: &user, name: "Paciente Local" }).await?;
    create!(Patient::factory().archived() { user: &user, name: "Paciente Arquivado" }).await?;
    let foreign = create!(Patient::factory() { name: "Paciente de Fora" }).await?;
    create!(Procedure::factory() { patient: &foreign, category: ProcedureCategory::BotulinumToxin }).await?;
    create!(PatientAgreement::factory() {
        patient: &foreign,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
    })
    .await?;

    app.get("/documents")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("documents/Index")
        .has_count("cards", 1)
        .equals("cards.0.name", "Paciente Local")
        .equals("cards.0.initial", "P")
        .has_count("cards.0.documents", 2);

    Ok(())
}

#[laravel::test]
async fn search_matches_name_or_cpf_and_never_another_professionals_patient(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Patient::factory() { user: &user, name: "Ana Beatriz", cpf: "111.111.111-11" }).await?;
    create!(Patient::factory() { user: &user, name: "Carlos Souza", cpf: "222.222.222-22" }).await?;
    create!(Patient::factory() { name: "Paciente de Fora", cpf: "123.456.789-00" }).await?;

    app.get("/documents?busca=Ana")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("cards", 1)
        .equals("cards.0.name", "Ana Beatriz")
        .equals("filters.search", "Ana");

    app.get("/documents?busca=222.222")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("cards", 1)
        .equals("cards.0.name", "Carlos Souza");

    app.get("/documents?busca=123.456.789-00")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("cards", 0);

    Ok(())
}

#[laravel::test]
async fn a_patient_with_no_signed_documents_is_fully_pending(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Souza", cpf: "111.111.111-11" }).await?;
    let id = patient.id;

    app.get("/documents")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("cards.0.isPending", true)
        .equals("cards.0.pendingCount", 2)
        .equals("cards.0.statusLabel", "2 pendências")
        .equals("cards.0.cpf", "111.111.111-11")
        .equals("cards.0.prontuarioUrl", format!("/patients/{id}/prontuario"))
        .equals(
            "cards.0.newContractUrl",
            format!("/patients/{id}/agreements/contrato-pagamento-antecipado"),
        )
        .equals(
            "cards.0.blankContractUrl",
            format!("/print/contrato-pagamento-antecipado/{id}?blank=1"),
        )
        .equals("cards.0.documents.0.key", "anamnese")
        .equals("cards.0.documents.0.title", "Anamnese")
        .equals("cards.0.documents.0.meta", "Toque para preencher")
        .equals("cards.0.documents.0.statusLabel", "Pendente")
        .equals(
            "cards.0.documents.0.href",
            format!("/patients/{id}/agreements/anamnese"),
        )
        .equals("cards.0.documents.0.printUrl", format!("/print/anamnese/{id}"))
        .equals("cards.0.documents.0.printTitle", "Imprimir documento em branco")
        .equals("cards.0.documents.0.deleteUrl", Value::Null)
        .equals("cards.0.documents.1.key", "image-authorization")
        .equals("cards.0.documents.1.title", "Autorização de Uso de Imagem")
        .equals(
            "cards.0.documents.1.printUrl",
            format!("/print/image-authorization/{id}"),
        );

    Ok(())
}

#[laravel::test]
async fn a_patient_with_every_document_signed_is_up_to_date(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    in_good_standing(&user, "Ana Em Dia").await?;

    app.get("/documents")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("cards.0.isPending", false)
        .equals("cards.0.pendingCount", 0)
        .equals("cards.0.statusLabel", "Em dia")
        .equals("cards.0.documents.0.meta", "Assinada em 12 de mar de 2026")
        .equals("cards.0.documents.0.statusLabel", "Assinada")
        .equals("cards.0.documents.0.printTitle", "Abrir documento assinado");

    Ok(())
}

#[laravel::test]
async fn an_unsigned_prepaid_contract_is_a_pending_row_that_can_be_deleted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = in_good_standing(&user, "Ana Contrato").await?;
    let draft = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
        form_data: json!({
            "procedimento": "Toxina botulínica",
            "valor_total": "1.200,00",
            "parcelas": [{ "valor": "600,00" }, { "valor": "600,00" }],
        }),
    })
    .await?;
    let signed = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
        form_data: json!({ "valor_total": "900,00", "num_parcelas": 3 }),
        signed_at: at("2026-02-10T12:00:00Z"),
    })
    .await?;
    let id = patient.id;

    app.get("/documents")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("cards.0.pendingCount", 1)
        .equals("cards.0.statusLabel", "1 pendência")
        .has_count("cards.0.documents", 4)
        .equals("cards.0.documents.0.key", format!("contrato-{}", draft.id))
        .equals("cards.0.documents.0.title", "Toxina botulínica")
        .equals("cards.0.documents.0.meta", "Contrato · R$ 1.200,00 em 2x")
        .equals("cards.0.documents.0.statusLabel", "Pendente")
        .equals("cards.0.documents.0.href", Value::Null)
        .equals(
            "cards.0.documents.0.printUrl",
            format!("/print/contrato-pagamento-antecipado/{id}?agreement={}", draft.id),
        )
        .equals("cards.0.documents.0.printTitle", "Imprimir este contrato")
        .equals(
            "cards.0.documents.0.deleteUrl",
            format!("/patients/{id}/agreements/{}", draft.id),
        )
        .equals("cards.0.documents.3.key", format!("contrato-{}", signed.id))
        .equals("cards.0.documents.3.title", "Procedimento não informado")
        .equals(
            "cards.0.documents.3.meta",
            "Contrato · R$ 900,00 em 3x · Assinado em 10 de fev de 2026",
        )
        .equals("cards.0.documents.3.statusLabel", "Assinado")
        .equals("cards.0.documents.3.deleteUrl", Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_superseded_prepaid_contract_leaves_no_row_of_its_own(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = in_good_standing(&user, "Paciente Renovado").await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
        signed_at: at("2026-02-10T12:00:00Z"),
        superseded_at: at("2026-03-10T12:00:00Z"),
    })
    .await?;
    let current = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
        signed_at: at("2026-03-10T12:00:00Z"),
    })
    .await?;

    app.get("/documents")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("cards.0.documents", 3)
        .equals("cards.0.documents.2.key", format!("contrato-{}", current.id))
        .equals("cards.0.statusLabel", "Em dia");

    Ok(())
}

#[laravel::test]
async fn the_pending_filter_keeps_pending_patients_and_cards_come_pending_first(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    in_good_standing(&user, "Ana Em Dia").await?;
    create!(Patient::factory() { user: &user, name: "Zilda Pendente" }).await?;

    app.get("/documents")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("cards", 2)
        .equals("cards.0.name", "Zilda Pendente")
        .equals("cards.0.isTourAnchor", true)
        .equals("cards.0.isOpen", true)
        .equals("cards.1.name", "Ana Em Dia")
        .equals("cards.1.isTourAnchor", false)
        .equals("cards.1.isOpen", false)
        .equals("filters.filter", "all");

    app.get("/documents?filtro=pending")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("cards", 1)
        .equals("cards.0.name", "Zilda Pendente")
        .equals("filters.filter", "pending");

    Ok(())
}

#[laravel::test]
async fn the_first_card_renders_open_even_when_up_to_date(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    in_good_standing(&user, "Ana Em Dia").await?;
    in_good_standing(&user, "Bruna Em Dia").await?;

    app.get("/documents")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("cards.0.name", "Ana Em Dia")
        .equals("cards.0.isTourAnchor", true)
        .equals("cards.0.isOpen", true)
        .equals("cards.1.isOpen", false);

    Ok(())
}

#[laravel::test]
async fn rows_come_pending_first_and_keep_their_source_order(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
        signed_at: at("2026-03-12T15:00:00Z"),
    })
    .await?;
    let older = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
        procedure_date: civil::date(2024, 1, 10),
    })
    .await?;
    let newer = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::FacialFilling,
        procedure_date: civil::date(2024, 6, 10),
    })
    .await?;

    app.get("/documents")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("cards.0.pendingCount", 3)
        .equals("cards.0.documents.0.key", "image-authorization")
        .equals("cards.0.documents.1.key", format!("procedure-{}", newer.id))
        .equals("cards.0.documents.2.key", format!("procedure-{}", older.id))
        .equals("cards.0.documents.3.key", "anamnese");

    Ok(())
}

#[laravel::test]
async fn only_signable_procedures_get_a_row_with_their_category(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = in_good_standing(&user, "Ana Categoria").await?;
    create!(Procedure::factory() { patient: &patient, category: ProcedureCategory::Peel }).await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        title: "Sculptra",
        category: ProcedureCategory::BioStimulator,
    })
    .await?;
    create!(ProcedureAgreement::factory() {
        procedure: &procedure,
        signed_at: at("2026-04-02T12:00:00Z"),
    })
    .await?;

    app.get("/documents")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("cards.0.documents", 3)
        .equals("cards.0.statusLabel", "Em dia")
        .equals("cards.0.documents.0.badge", Value::Null)
        .equals("cards.0.documents.2.key", format!("procedure-{}", procedure.id))
        .equals("cards.0.documents.2.title", "Sculptra")
        .equals("cards.0.documents.2.badge", "Bio-estimulador")
        .equals("cards.0.documents.2.meta", "Assinado em 02 de abr de 2026")
        .equals("cards.0.documents.2.statusLabel", "Assinado")
        .equals(
            "cards.0.documents.2.href",
            format!("/procedures/{}/agreement", procedure.id),
        )
        .equals(
            "cards.0.documents.2.printUrl",
            format!("/print/procedure/{}", procedure.id),
        );

    Ok(())
}

#[laravel::test]
async fn deleting_a_draft_from_the_documents_centre_returns_there(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let draft = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPagamentoAntecipado,
    })
    .await?;

    app.delete(format!("/patients/{}/agreements/{}", patient.id, draft.id))
        .acting_as(&user)
        .from("/documents")
        .await
        .assert_redirect_to("/documents");

    assert!(PatientAgreement::find(draft.id).await?.is_none());

    Ok(())
}
