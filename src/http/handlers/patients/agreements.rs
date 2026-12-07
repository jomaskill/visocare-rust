use std::cmp::Reverse;

use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::Serialize;
use serde_json::Value;

use crate::models::{
    Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureAgreement, ProcedureCategory, User,
};
use crate::support::signing_links::{self, ActiveLinks, RowShare};
use crate::support::{dates, legal_time, storage};

pub mod anamnese;
pub mod desistencia;
pub mod image_authorization;
pub mod prepaid_contract;
pub mod service_contract;

/// The patient's documents: the terms they fill in themselves, one consent
/// per procedure, the contracts the clinic prepares, and every version a
/// later signature replaced.
pub async fn index(Authenticated(user): Authenticated<User>, patient: Patient) -> laravel::Result<Page> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    head::merge(Head::new().title("Documentos").hidden_from_robots());

    let agreements = PatientAgreement::query()
        .filter(PatientAgreement::patient_id.eq(patient.id))
        .get()
        .await?;

    // A link issued yesterday stays copyable today: losing the message it was
    // pasted into should not put a second link into circulation.
    let links = ActiveLinks::of(&[patient.id]).await?;

    let patient_terms = vec![
        document(&patient, &agreements, PatientAgreementType::Anamnese, &links)?,
        document(&patient, &agreements, PatientAgreementType::ImageAuthorization, &links)?,
    ];

    let clinic_contracts = vec![
        document(
            &patient,
            &agreements,
            PatientAgreementType::ContratoPrestacaoServicos,
            &links,
        )?,
        document(
            &patient,
            &agreements,
            PatientAgreementType::DesistenciaInterrupcao,
            &links,
        )?,
    ];

    Ok(inertia::render(
        "patients/Agreements",
        props! {
            patient => props! {
                id => patient.id,
                name => patient.name.clone(),
                phone => patient.phone.clone(),
            },
            canShareLinks => signing_links::links_allowed_for(&patient),
            patientTerms => patient_terms,
            procedures => procedure_terms(&patient, &links).await?,
            clinicContracts => clinic_contracts,
            prepaidContracts => prepaid_contracts(&patient, &agreements, &links)?,
            superseded => superseded(&patient, &agreements)?,
        },
    ))
}

/// Only a prepaid contract nobody has signed can be thrown away; its stored
/// draft goes with it. A pending professional signature is left alone, as the
/// Livewire hub did.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    contract: PatientAgreement,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;
    laravel::abort_unless(
        contract.patient_id == patient.id
            && contract.kind == PatientAgreementType::ContratoPagamentoAntecipado
            && contract.signed_at.is_none()
            && contract.superseded_at.is_none(),
        403,
    )?;

    if let Some(path) = contract.storage_path.as_deref().filter(|path| !path.is_empty()) {
        // Rows from before the disk was recorded live on the PHP app's default disk...
        let disk = contract.storage_disk.as_deref().unwrap_or(storage::PHOTOS);

        storage::delete_document(disk, path).await?;
    }

    contract.delete().await?;

    inertia::flash("toast", "Contrato excluído.")?;

    Ok(Redirect::back())
}

/// One row of the hub. The status is said once, by `status`; `note` carries
/// detail only.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    kind: PatientAgreementType,
    title: &'static str,
    href: String,
    signed: bool,
    status: &'static str,
    note: String,
    print_url: String,
    /// Where to prepare a contract that has no draft to sign yet.
    fill_href: Option<String>,
    share: Option<RowShare>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProcedureTerm {
    id: i64,
    title: String,
    category: ProcedureCategory,
    category_label: &'static str,
    href: String,
    signed: bool,
    status: &'static str,
    note: String,
    print_url: String,
    share: Option<RowShare>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PrepaidSection {
    summary: String,
    new_href: String,
    blank_print_url: String,
    contracts: Vec<PrepaidContract>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PrepaidContract {
    id: i64,
    procedure: String,
    summary: String,
    signed: bool,
    status: &'static str,
    print_url: String,
    share: Option<RowShare>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SupersededVersion {
    id: i64,
    title: &'static str,
    note: String,
    print_url: String,
}

fn document(
    patient: &Patient,
    agreements: &[PatientAgreement],
    kind: PatientAgreementType,
    links: &ActiveLinks,
) -> laravel::Result<Document> {
    let current = agreements
        .iter()
        .filter(|agreement| agreement.kind == kind && agreement.superseded_at.is_none())
        .max_by_key(|agreement| (agreement.version, agreement.id));

    let signed_on = current
        .and_then(|agreement| agreement.signed_at)
        .map(written)
        .transpose()?;
    let signed_word = kind.signed_word();
    let href = kind.form_path(patient.id);

    let fill_href = match (signed_on.is_some(), kind.requires_clinic_draft()) {
        (false, true) if prepared_draft(agreements, kind).is_none() => Some(href.clone()),
        _ => None,
    };

    // A clinic contract's link opens the one draft the clinic prepared; the
    // patient's own terms are reached through the patient.
    let shared_id = if kind.requires_clinic_draft() {
        prepared_draft(agreements, kind).map(|draft| draft.id)
    } else {
        Some(patient.id)
    };
    let share = shared_id
        .filter(|_| signed_on.is_none())
        .map(|id| links.share(patient.id, kind.print_type(), id, share_label(kind)));

    Ok(Document {
        kind,
        title: kind.label(),
        href,
        signed: signed_on.is_some(),
        status: if signed_on.is_some() { signed_word } else { "Pendente" },
        note: match &signed_on {
            Some(day) => format!("{signed_word} em {day}"),
            None => "Toque para preencher".to_string(),
        },
        print_url: format!("/print/{}/{}", kind.print_type(), patient.id),
        fill_href,
        share,
    })
}

/// The unsigned document a link would point at, for the types the clinic has
/// to fill in first.
fn prepared_draft(agreements: &[PatientAgreement], kind: PatientAgreementType) -> Option<&PatientAgreement> {
    agreements
        .iter()
        .filter(|agreement| {
            agreement.kind == kind && agreement.signed_at.is_none() && agreement.superseded_at.is_none()
        })
        .max_by_key(|agreement| agreement.id)
}

/// `Other` has no consent term, so it has no row here.
async fn procedure_terms(patient: &Patient, links: &ActiveLinks) -> laravel::Result<Vec<ProcedureTerm>> {
    let procedures: Vec<Procedure> = patient
        .procedures()
        .filter(Procedure::category.ne(ProcedureCategory::Other))
        .order_by(Procedure::procedure_date.desc())
        .order_by(Procedure::id.desc())
        .get()
        .await?;

    let ids: Vec<i64> = procedures.iter().map(|procedure| procedure.id).collect();

    let agreements = ProcedureAgreement::query()
        .filter(ProcedureAgreement::procedure_id.is_in(&ids))
        .filter(ProcedureAgreement::superseded_at.is_null())
        .get()
        .await?;

    procedures
        .into_iter()
        .map(|procedure| {
            let signed_on = agreements
                .iter()
                .filter(|agreement| agreement.procedure_id == procedure.id)
                .max_by_key(|agreement| (agreement.version, agreement.id))
                .and_then(|agreement| agreement.signed_at)
                .map(written)
                .transpose()?;

            let performed = written_date(procedure.procedure_date);

            Ok(ProcedureTerm {
                id: procedure.id,
                category: procedure.category,
                category_label: procedure.category.label(),
                href: format!("/procedures/{}/agreement", procedure.id),
                signed: signed_on.is_some(),
                status: if signed_on.is_some() { "Assinado" } else { "Pendente" },
                note: match &signed_on {
                    Some(day) => format!("{performed} · Assinado em {day}"),
                    None => performed,
                },
                print_url: format!("/print/procedure/{}", procedure.id),
                share: signed_on.is_none().then(|| {
                    links.share(
                        patient.id,
                        "procedure",
                        procedure.id,
                        format!("Termo de Consentimento — {}", procedure.category.label()),
                    )
                }),
                title: procedure.title,
            })
        })
        .collect()
}

/// A patient may hold several prepaid contracts, one per procedure being paid
/// off. Unsigned drafts first, as Postgres sorts a null `signed_at` when
/// descending.
fn prepaid_contracts(
    patient: &Patient,
    agreements: &[PatientAgreement],
    links: &ActiveLinks,
) -> laravel::Result<PrepaidSection> {
    let mut contracts: Vec<&PatientAgreement> = agreements
        .iter()
        .filter(|agreement| {
            agreement.kind == PatientAgreementType::ContratoPagamentoAntecipado && agreement.superseded_at.is_none()
        })
        .collect();

    contracts.sort_by_key(|contract| {
        (
            contract.signed_at.is_some(),
            Reverse(contract.signed_at),
            Reverse(contract.id),
        )
    });

    let summary = match contracts.len() {
        0 => "Execução após a quitação integral".to_string(),
        1 => "1 contrato · execução após a quitação".to_string(),
        count => format!("{count} contratos · execução após a quitação"),
    };

    let rows = contracts
        .into_iter()
        .map(|contract| prepaid_row(patient, contract, links))
        .collect::<laravel::Result<Vec<_>>>()?;

    Ok(PrepaidSection {
        summary,
        new_href: PatientAgreementType::ContratoPagamentoAntecipado.form_path(patient.id),
        blank_print_url: format!("/print/contrato-pagamento-antecipado/{}?blank=1", patient.id),
        contracts: rows,
    })
}

fn prepaid_row(
    patient: &Patient,
    contract: &PatientAgreement,
    links: &ActiveLinks,
) -> laravel::Result<PrepaidContract> {
    let field = |key: &str| contract.form_data.as_ref().and_then(|data| data.get(key));

    let procedure = field("procedimento")
        .and_then(text)
        .unwrap_or_else(|| "Procedimento não informado".to_string());

    let mut summary = format!(
        "R$ {}",
        field("valor_total").and_then(text).unwrap_or_else(|| "—".to_string())
    );

    let instalments = match field("parcelas") {
        Some(Value::Array(parcelas)) if !parcelas.is_empty() => Some(parcelas.len().to_string()),
        _ => field("num_parcelas").and_then(text).filter(|count| count != "0"),
    };

    if let Some(count) = instalments {
        summary.push_str(&format!(" em {count}x"));
    }

    if let Some(signed_at) = contract.signed_at {
        summary.push_str(&format!(" · assinado em {}", written(signed_at)?));
    }

    Ok(PrepaidContract {
        id: contract.id,
        procedure,
        summary,
        signed: contract.signed_at.is_some(),
        status: if contract.signed_at.is_some() {
            "Assinado"
        } else {
            "Pendente"
        },
        print_url: format!(
            "/print/contrato-pagamento-antecipado/{}?agreement={}",
            patient.id, contract.id
        ),
        share: contract.signed_at.is_none().then(|| {
            let kind = PatientAgreementType::ContratoPagamentoAntecipado;

            links.share(patient.id, kind.print_type(), contract.id, kind.label())
        }),
    })
}

/// The document's name as the patient reads it in the WhatsApp message.
fn share_label(kind: PatientAgreementType) -> &'static str {
    match kind {
        PatientAgreementType::DesistenciaInterrupcao => "Termo de Desistência / Interrupção",
        other => other.label(),
    }
}

/// Versions a later signature replaced stay on record and stay printable.
fn superseded(patient: &Patient, agreements: &[PatientAgreement]) -> laravel::Result<Vec<SupersededVersion>> {
    let mut previous: Vec<&PatientAgreement> = agreements
        .iter()
        .filter(|agreement| agreement.superseded_at.is_some())
        .collect();

    previous.sort_by_key(|agreement| Reverse(agreement.superseded_at));

    previous
        .into_iter()
        .map(|agreement| {
            let signed_on = agreement.signed_at.map(written).transpose()?;
            let replaced_on = agreement.superseded_at.map(written).transpose()?;

            Ok(SupersededVersion {
                id: agreement.id,
                title: agreement.kind.label(),
                note: format!(
                    "Via {} · assinada em {} · substituída em {}",
                    agreement.version,
                    signed_on.as_deref().unwrap_or("—"),
                    replaced_on.unwrap_or_default(),
                ),
                print_url: format!(
                    "/print/{}/{}?agreement={}",
                    agreement.kind.print_type(),
                    patient.id,
                    agreement.id
                ),
            })
        })
        .collect()
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// `12 de mar de 2026`, Carbon's `d \d\e M \d\e Y` in Portuguese, on the
/// Brasília calendar.
fn written(moment: Timestamp) -> laravel::Result<String> {
    Ok(written_date(moment.in_tz(legal_time::TIMEZONE)?.date()))
}

fn written_date(date: civil::Date) -> String {
    let short = dates::short(date);
    let month = short.split_once(' ').map_or("", |(_, month)| month);

    format!("{:02} de {month} de {}", date.day(), date.year())
}
