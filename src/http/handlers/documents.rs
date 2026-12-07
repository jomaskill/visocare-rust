use std::cmp::Reverse;

use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{
    Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureAgreement, ProcedureCategory, User,
};
use crate::support::{dates, legal_time};

/// The three procedure categories that carry a term the patient has to sign.
const SIGNABLE_CATEGORIES: [ProcedureCategory; 3] = [
    ProcedureCategory::BotulinumToxin,
    ProcedureCategory::BioStimulator,
    ProcedureCategory::FacialFilling,
];

#[laravel::query]
#[derive(Serialize)]
pub struct DocumentFilters {
    #[validate(max_length(100))]
    pub busca: Option<String>,
    pub filtro: Option<DocumentFilter>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DocumentFilter {
    All,
    Pending,
}

/// One patient of the documents centre, finished for the page.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    id: i64,
    name: String,
    cpf: Option<String>,
    initial: String,
    prontuario_url: String,
    new_contract_url: String,
    blank_contract_url: String,
    documents: Vec<Row>,
    pending_count: usize,
    is_pending: bool,
    status_label: String,
    /// The first card hosts the tour's `documents-rows` anchor, and the tour
    /// skips a step whose target is hidden, so that card renders open.
    is_tour_anchor: bool,
    is_open: bool,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum RowIcon {
    Anamnese,
    ImageAuthorization,
    Contract,
    Procedure,
}

/// One document on a card. The status is said once, by `status_label`;
/// `meta` carries detail only.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    key: String,
    icon: RowIcon,
    title: String,
    /// Identity, not status: the procedure's category.
    badge: Option<&'static str>,
    meta: String,
    is_pending: bool,
    href: Option<String>,
    print_url: String,
    print_title: &'static str,
    status_label: &'static str,
    /// Only a prepaid contract nobody has signed can be thrown away.
    delete_url: Option<String>,
}

/// Every patient of the professional with the documents they owe, the ones
/// still pending first.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<DocumentFilters>,
) -> laravel::Result<Page> {
    head::merge(Head::new().title("Documentos").hidden_from_robots());

    let search = filters.busca.as_deref().map(str::trim).filter(|term| !term.is_empty());
    let filter = filters.filtro.unwrap_or(DocumentFilter::All);

    let mut cards = cards(&user, search).await?;

    if filter == DocumentFilter::Pending {
        cards.retain(|card| card.is_pending);
    }

    cards.sort_by_key(|card| !card.is_pending);

    for (index, card) in cards.iter_mut().enumerate() {
        card.is_tour_anchor = index == 0;
        card.is_open = card.is_pending || card.is_tour_anchor;
    }

    Ok(inertia::render(
        "documents/Index",
        props! {
            cards => cards,
            filters => props! {
                search => search.unwrap_or_default(),
                filter,
            },
        },
    ))
}

async fn cards(user: &User, search: Option<&str>) -> laravel::Result<Vec<Card>> {
    let patients = Patient::query()
        .filter(Patient::for_user(user))
        .filter(search.map(|term| Patient::name_like(term) | Patient::cpf.contains(term)))
        .order_by(Patient::name.asc())
        .order_by(Patient::id.asc())
        .get()
        .await?;

    let patient_ids: Vec<i64> = patients.iter().map(|patient| patient.id).collect();

    let agreements = PatientAgreement::query()
        .filter(PatientAgreement::patient_id.is_in(&patient_ids))
        .filter(PatientAgreement::superseded_at.is_null())
        .get()
        .await?;

    let procedures = Procedure::query()
        .filter(Procedure::patient_id.is_in(&patient_ids))
        .filter(Procedure::category.is_in(SIGNABLE_CATEGORIES))
        .order_by(Procedure::procedure_date.desc())
        .order_by(Procedure::id.desc())
        .get()
        .await?;

    let procedure_ids: Vec<i64> = procedures.iter().map(|procedure| procedure.id).collect();

    let procedure_agreements = ProcedureAgreement::query()
        .filter(ProcedureAgreement::procedure_id.is_in(&procedure_ids))
        .filter(ProcedureAgreement::superseded_at.is_null())
        .get()
        .await?;

    patients
        .iter()
        .map(|patient| {
            let agreements: Vec<&PatientAgreement> = agreements
                .iter()
                .filter(|agreement| agreement.patient_id == patient.id)
                .collect();
            let procedures: Vec<&Procedure> = procedures
                .iter()
                .filter(|procedure| procedure.patient_id == patient.id)
                .collect();

            card(patient, &agreements, &procedures, &procedure_agreements)
        })
        .collect()
}

fn card(
    patient: &Patient,
    agreements: &[&PatientAgreement],
    procedures: &[&Procedure],
    procedure_agreements: &[ProcedureAgreement],
) -> laravel::Result<Card> {
    let mut rows = vec![
        term_row(patient, agreements, PatientAgreementType::Anamnese)?,
        term_row(patient, agreements, PatientAgreementType::ImageAuthorization)?,
    ];

    let mut contracts: Vec<&PatientAgreement> = agreements
        .iter()
        .copied()
        .filter(|agreement| agreement.kind == PatientAgreementType::ContratoPagamentoAntecipado)
        .collect();

    // Unsigned drafts first, as Postgres sorts a null `signed_at` when descending.
    contracts.sort_by_key(|contract| {
        (
            contract.signed_at.is_some(),
            Reverse(contract.signed_at),
            Reverse(contract.id),
        )
    });

    for contract in contracts {
        rows.push(prepaid_contract_row(patient, contract)?);
    }

    for procedure in procedures {
        let agreement = procedure_agreements
            .iter()
            .filter(|agreement| agreement.procedure_id == procedure.id)
            .max_by_key(|agreement| (agreement.version, agreement.id));

        rows.push(procedure_row(procedure, agreement)?);
    }

    rows.sort_by_key(|row| !row.is_pending);

    let pending_count = rows.iter().filter(|row| row.is_pending).count();

    Ok(Card {
        id: patient.id,
        name: patient.name.clone(),
        cpf: patient.cpf.clone(),
        initial: patient
            .name
            .chars()
            .next()
            .map(|first| first.to_uppercase().collect())
            .unwrap_or_default(),
        prontuario_url: format!("/patients/{}/prontuario", patient.id),
        new_contract_url: form_path(patient, PatientAgreementType::ContratoPagamentoAntecipado),
        blank_contract_url: format!("/print/contrato-pagamento-antecipado/{}?blank=1", patient.id),
        documents: rows,
        pending_count,
        is_pending: pending_count > 0,
        status_label: status_label(pending_count),
        is_tour_anchor: false,
        is_open: false,
    })
}

fn status_label(pending_count: usize) -> String {
    match pending_count {
        0 => "Em dia".to_string(),
        1 => "1 pendência".to_string(),
        count => format!("{count} pendências"),
    }
}

/// The anamnese and the image authorization: the terms every patient fills in.
fn term_row(patient: &Patient, agreements: &[&PatientAgreement], kind: PatientAgreementType) -> laravel::Result<Row> {
    let signed_at = agreements
        .iter()
        .filter(|agreement| agreement.kind == kind)
        .max_by_key(|agreement| (agreement.version, agreement.id))
        .and_then(|agreement| agreement.signed_at);

    let signed = signed_at.is_some();

    Ok(Row {
        key: print_type(kind).to_string(),
        icon: if kind == PatientAgreementType::Anamnese {
            RowIcon::Anamnese
        } else {
            RowIcon::ImageAuthorization
        },
        title: label(kind).to_string(),
        badge: None,
        meta: match signed_at {
            Some(moment) => format!("Assinada em {}", written(moment)?),
            None => "Toque para preencher".to_string(),
        },
        is_pending: !signed,
        href: Some(form_path(patient, kind)),
        print_url: format!("/print/{}/{}", print_type(kind), patient.id),
        print_title: print_title(signed),
        status_label: if signed { "Assinada" } else { "Pendente" },
        delete_url: None,
    })
}

fn prepaid_contract_row(patient: &Patient, contract: &PatientAgreement) -> laravel::Result<Row> {
    let field = |key: &str| contract.form_data.as_ref().and_then(|data| data.get(key));
    let signed = contract.signed_at.is_some();

    let mut meta = format!(
        "Contrato · R$ {}",
        field("valor_total").and_then(text).unwrap_or_else(|| "—".to_string())
    );

    let instalments = match field("parcelas") {
        Some(Value::Array(parcelas)) if !parcelas.is_empty() => Some(parcelas.len().to_string()),
        _ => field("num_parcelas").and_then(text),
    };

    if let Some(count) = instalments {
        meta.push_str(&format!(" em {count}x"));
    }

    if let Some(moment) = contract.signed_at {
        meta.push_str(&format!(" · Assinado em {}", written(moment)?));
    }

    Ok(Row {
        key: format!("contrato-{}", contract.id),
        icon: RowIcon::Contract,
        title: field("procedimento")
            .and_then(text)
            .unwrap_or_else(|| "Procedimento não informado".to_string()),
        badge: None,
        meta,
        is_pending: !signed,
        href: None,
        print_url: format!(
            "/print/contrato-pagamento-antecipado/{}?agreement={}",
            patient.id, contract.id
        ),
        print_title: "Imprimir este contrato",
        status_label: if signed { "Assinado" } else { "Pendente" },
        delete_url: (!signed).then(|| format!("/patients/{}/agreements/{}", patient.id, contract.id)),
    })
}

fn procedure_row(procedure: &Procedure, agreement: Option<&ProcedureAgreement>) -> laravel::Result<Row> {
    let signed_at = agreement.and_then(|agreement| agreement.signed_at);
    let signed = signed_at.is_some();

    Ok(Row {
        key: format!("procedure-{}", procedure.id),
        icon: RowIcon::Procedure,
        title: procedure.title.clone(),
        badge: Some(procedure.category.label()),
        meta: match signed_at {
            Some(moment) => format!("Assinado em {}", written(moment)?),
            None => "Toque para assinar".to_string(),
        },
        is_pending: !signed,
        href: Some(format!("/procedures/{}/agreement", procedure.id)),
        print_url: format!("/print/procedure/{}", procedure.id),
        print_title: print_title(signed),
        status_label: if signed { "Assinado" } else { "Pendente" },
        delete_url: None,
    })
}

fn print_title(signed: bool) -> &'static str {
    if signed {
        "Abrir documento assinado"
    } else {
        "Imprimir documento em branco"
    }
}

// The same wording and paths as the agreements hub. They move onto
// `PatientAgreementType` with the image-authorization port; until both land,
// the copies keep this page from touching the hub's file.
fn label(kind: PatientAgreementType) -> &'static str {
    match kind {
        PatientAgreementType::ImageAuthorization => "Autorização de Uso de Imagem",
        PatientAgreementType::Anamnese => "Anamnese",
        PatientAgreementType::ContratoPrestacaoServicos => "Contrato de Prestação de Serviços",
        PatientAgreementType::ContratoPagamentoAntecipado => "Contrato com Pagamento Antecipado",
        PatientAgreementType::DesistenciaInterrupcao => "Desistência / Interrupção de Tratamento",
    }
}

fn print_type(kind: PatientAgreementType) -> &'static str {
    match kind {
        PatientAgreementType::ImageAuthorization => "image-authorization",
        PatientAgreementType::Anamnese => "anamnese",
        PatientAgreementType::ContratoPrestacaoServicos => "contrato-prestacao-servicos",
        PatientAgreementType::ContratoPagamentoAntecipado => "contrato-pagamento-antecipado",
        PatientAgreementType::DesistenciaInterrupcao => "desistencia-interrupcao",
    }
}

fn form_path(patient: &Patient, kind: PatientAgreementType) -> String {
    let form = match kind {
        PatientAgreementType::ContratoPrestacaoServicos => "contrato-servicos",
        other => print_type(other),
    };

    format!("/patients/{}/agreements/{form}", patient.id)
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// `12 de mar de 2026` on the Brasília calendar.
fn written(moment: Timestamp) -> laravel::Result<String> {
    let date: civil::Date = moment.in_tz(legal_time::TIMEZONE)?.date();
    let short = dates::short(date);
    let month = short.split_once(' ').map_or("", |(_, month)| month);

    Ok(format!("{:02} de {month} de {}", date.day(), date.year()))
}
