use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp, civil};
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::http::handlers::procedure_products;
use crate::models::{Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureCategory, User};
use crate::support::chromium::PrintOptions;
use crate::support::{dates, legal_time, pdf, procedure_agreements};

/// Every answer the document prints, as the anamnese stores them.
const QUESTIONS: [&str; 23] = [
    "queixa_principal",
    "em_tratamento_medico",
    "bom_estado_saude",
    "usa_medicamento",
    "qual_medicamento",
    "tomou_anestesico",
    "reacao_anestesico",
    "tem_alergia",
    "qual_alergia",
    "remedio_temperatura_crianca",
    "qual_remedio",
    "sangra_muito",
    "dor_no_peito",
    "fez_cirurgia",
    "usa_marcapasso",
    "sinusite",
    "doenca_familia",
    "dor_cabeca_mandibula",
    "dificuldade_abrir_boca",
    "gravida_amamentando",
    "info_adicional_saude",
    "equipamento_especial",
    "exames_complementares",
];

/// The procedures picked for the document, as `procedures[]=` ids.
#[laravel::query]
pub struct Selection {
    #[default]
    pub procedures: Vec<i64>,
}

/// A procedure the professional may include, as the picker lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Choice {
    id: i64,
    title: String,
    category: ProcedureCategory,
    category_label: &'static str,
    date: String,
    returns: usize,
}

/// The prontuário and the footer Chromium repeats on every page of it.
pub struct Document {
    pub body: String,
    pub footer: String,
}

/// "Gerar Prontuário": the patient's procedures to pick from, and whether the
/// two things the document needs, a filled anamnese and the professional's
/// signature, are in place.
pub async fn create(Authenticated(user): Authenticated<User>, patient: Patient) -> laravel::Result<Page> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    head::merge(Head::new().title("Gerar Prontuário").hidden_from_robots());

    let procedures: Vec<Choice> = patient
        .procedures()
        .with(Procedure::returns)
        .order_by(Procedure::procedure_date.desc())
        .order_by(Procedure::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|procedure| Choice {
            id: procedure.id,
            category: procedure.category,
            category_label: procedure.category.label(),
            date: written(procedure.procedure_date),
            returns: procedure.returns.len(),
            title: procedure.title,
        })
        .collect();

    Ok(inertia::render(
        "patients/Prontuario",
        props! {
            patient => props! {
                id => patient.id,
                name => patient.name.clone(),
            },
            procedures => procedures,
            hasAnamnese => anamnese_answers(&patient).await?.is_some(),
            hasSignature => user.signature_data.as_deref().is_some_and(|data| !data.is_empty()),
        },
    ))
}

/// The prontuário PDF for the picked procedures, oldest first.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    Query(selection): Query<Selection>,
) -> laravel::Result<Response> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    if selection.procedures.is_empty() {
        invalid!(procedures => "Selecione ao menos um procedimento.");
    }

    let generated_at = laravel::now().timestamp();
    let document = document(&patient, &selection.procedures, &user, generated_at).await?;
    let pdf = pdf::html_to_pdf(&document.body, &PrintOptions::document(document.footer)).await?;

    let filename = format!(
        "prontuario_{}_{}.pdf",
        patient.name.ascii().slug(),
        generated_at.in_tz(legal_time::TIMEZONE)?.format("%Y%m%d_%H%M%S"),
    );

    Ok(Download::new(filename, pdf)
        .with_headers([("cache-control", "private, no-store, max-age=0")])
        .into_response())
}

/// The prontuário as HTML, ready to print: the patient, the current
/// anamnese, the picked procedures (other patients' ids are ignored) and the
/// professional's signature.
pub async fn document(
    patient: &Patient,
    procedure_ids: &[i64],
    professional: &User,
    generated_at: Timestamp,
) -> laravel::Result<Document> {
    let procedures: Vec<Value> = Procedure::query()
        .filter(Procedure::patient_id.eq(patient.id))
        .filter(Procedure::id.is_in(procedure_ids.to_vec()))
        .with(Procedure::returns)
        .with(Procedure::products)
        .order_by(Procedure::procedure_date.asc())
        .order_by(Procedure::id.asc())
        .get()
        .await?
        .iter()
        .map(procedure_entry)
        .collect();

    let answers = anamnese_answers(patient).await?;
    let local = generated_at.in_tz(legal_time::TIMEZONE)?;
    let display_name = match professional.title.as_deref().filter(|title| !title.is_empty()) {
        Some(title) => format!("{title} {}", professional.name),
        None => professional.name.clone(),
    };

    let data = json!({
        "patient": {
            "name": patient.name,
            "cpf": patient.cpf.as_deref().filter(|cpf| !cpf.is_empty()),
            "phone": patient.phone.as_deref().filter(|phone| !phone.is_empty()),
        },
        "professional": {
            "name": display_name,
            "registration": professional.professional_registration(),
            "signature_data": professional.signature_data.as_deref().filter(|data| !data.is_empty()),
        },
        "generated_at": local.format("%d/%m/%Y %H:%M").to_string(),
        "generated_on": dates::long(local.date()),
        "diseases": answers.as_ref().map(diseases),
        "visits": answers.as_ref().map(visits).unwrap_or_default(),
        "anamnese": answers.as_ref().map(printed_answers),
        "procedures": procedures,
    });

    Ok(Document {
        body: view("prontuario.template", data.clone()).render()?.into_string(),
        footer: view("prontuario.footer", data).render()?.into_string(),
    })
}

/// The current anamnese's answers, when there are any to print.
async fn anamnese_answers(patient: &Patient) -> laravel::Result<Option<Value>> {
    Ok(PatientAgreement::current(patient, PatientAgreementType::Anamnese)
        .await?
        .and_then(|anamnese| anamnese.form_data)
        .filter(is_filled))
}

fn procedure_entry(procedure: &Procedure) -> Value {
    let mut returns: Vec<_> = procedure.returns.iter().collect();
    returns.sort_by_key(|visit| (visit.return_date, visit.id));

    json!({
        "title": procedure.title,
        "category_label": procedure.category.label(),
        "date": written(procedure.procedure_date),
        "price": procedure.price.filter(|cents| *cents != 0).and(procedure.formatted_price()),
        "description": procedure.description.as_deref().filter(|text| !text.is_empty()),
        "face_marking": procedure_agreements::marking(procedure),
        "products": procedure_products::entries(&procedure.products),
        "returns": returns
            .into_iter()
            .map(|visit| json!({
                "date": written(visit.return_date),
                "notes": visit.notes.as_deref().filter(|notes| !notes.is_empty()),
            }))
            .collect::<Vec<_>>(),
    })
}

/// The answers the document reads, every one present: a question the stored
/// answers lack prints as unanswered.
fn printed_answers(answers: &Value) -> Value {
    QUESTIONS
        .into_iter()
        .map(|question| (question.to_owned(), answers[question].clone()))
        .collect::<Map<String, Value>>()
        .into()
}

/// Question 11: the diseases ticked, in the order the form stored them.
fn diseases(answers: &Value) -> String {
    answers["doencas"]
        .as_object()
        .map(|ticked| {
            ticked
                .iter()
                .filter(|(_, value)| is_filled(value))
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

/// The visit slots with a date or a value written in.
fn visits(answers: &Value) -> Vec<Value> {
    answers["visits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|visit| is_filled(&visit["date"]) || is_filled(&visit["value"]))
        .map(|visit| {
            json!({
                "date": text_or_dash(&visit["date"]),
                "value": text_or_dash(&visit["value"]),
            })
        })
        .collect()
}

fn text_or_dash(value: &Value) -> String {
    match value {
        Value::String(text) if !text.is_empty() => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => "—".to_owned(),
    }
}

/// PHP's truthiness, which the Blade template tested the answers with.
fn is_filled(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        Value::Array(items) => !items.is_empty(),
        Value::Object(fields) => !fields.is_empty(),
    }
}

/// `12 de mar de 2026`, Carbon's `d \d\e M \d\e Y` in Portuguese.
fn written(date: civil::Date) -> String {
    let short = dates::short(date);
    let month = short.split_once(' ').map_or("", |(_, month)| month);

    format!("{:02} de {month} de {}", date.day(), date.year())
}
