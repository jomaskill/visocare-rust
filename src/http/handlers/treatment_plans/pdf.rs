use std::collections::BTreeMap;

use laravel::auth::Authenticated;
use laravel::http::Download;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::models::{TreatmentPlan, User};
use crate::support::chromium::{self, PrintOptions};
use crate::support::money::brl;
use crate::support::{dates, face_markers, legal_time};

mod visual;

/// The draft the editor holds, which the PDF prints without saving it.
#[laravel::input]
#[validate(authenticated)]
pub struct DraftPlan {
    /// The pad's objects as JSON text, as the save form sends them.
    #[validate(json.message("O campo :attribute deve conter um JSON válido."))]
    pub markers: Option<String>,
}

/// The saved plan, opened in the browser (`PdfController`).
pub async fn show(
    Authenticated(user): Authenticated<User>,
    mut treatment_plan: TreatmentPlan,
) -> laravel::Result<Response> {
    laravel::abort_unless(treatment_plan.is_owned_by(&user), 403)?;

    treatment_plan.load(TreatmentPlan::patient).await?;

    let markers = face_markers::normalize(treatment_plan.markers.as_array().map(Vec::as_slice).unwrap_or_default());
    let pdf = print(&treatment_plan, &user, &markers, i64::from(treatment_plan.total_price)).await?;
    let filename = filename(&treatment_plan)?;

    Ok(Download::new(&filename, pdf)
        .with_header("content-disposition", format!("inline; filename=\"{filename}\""))
        .into_response())
}

/// The editor's unsaved markers on the saved photo, downloaded
/// (`Edit::downloadPdf`).
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut treatment_plan: TreatmentPlan,
    Valid(draft): Valid<DraftPlan>,
) -> laravel::Result<Download> {
    laravel::abort_unless(treatment_plan.is_owned_by(&user), 403)?;

    treatment_plan.load(TreatmentPlan::patient).await?;

    let stored = treatment_plan.markers.as_array().map(Vec::as_slice).unwrap_or_default();
    let markers = match draft.markers.as_deref() {
        Some(text) => super::markers_from(Some(text), stored),
        None => face_markers::normalize(stored),
    };
    let total = face_markers::total(&markers);
    let pdf = print(&treatment_plan, &user, &markers, total).await?;

    Ok(Download::new(filename(&treatment_plan)?, pdf))
}

async fn print(plan: &TreatmentPlan, professional: &User, markers: &[Value], total: i64) -> laravel::Result<Vec<u8>> {
    let pages = pages(plan, professional, markers, total).await?;

    chromium::html_to_pdf(&pages.body, &PrintOptions::document(pages.footer)).await
}

/// The document and the footer Chromium repeats on every page.
pub struct Pages {
    pub body: String,
    pub footer: String,
}

#[derive(Serialize)]
struct Document {
    professional: Professional,
    title: String,
    display_id: String,
    patient_name: String,
    patient_cpf: Option<String>,
    issued_on: String,
    generated_at: String,
    date_line: String,
    visual: visual::Visual,
    phases: Vec<Phase>,
    service_count: usize,
    phase_count: usize,
    total: String,
}

#[derive(Serialize)]
struct Professional {
    name: String,
    registration: Option<String>,
    signature: Option<String>,
}

#[derive(Serialize)]
struct Phase {
    label: String,
    color: &'static str,
    total: String,
    services: Vec<Service>,
}

#[derive(Serialize)]
struct Service {
    label: String,
    quantity: String,
    unit: String,
    unit_price: String,
    total: String,
}

/// The plan's patient must be loaded. Dates are Brasília's.
pub async fn pages(plan: &TreatmentPlan, professional: &User, markers: &[Value], total: i64) -> laravel::Result<Pages> {
    let now = laravel::now().in_tz(legal_time::TIMEZONE)?;
    let phases = phases(markers);
    let background = visual::background(plan.background_image_path.as_deref()).await;

    let document = Document {
        professional: Professional {
            name: match professional.title.as_deref().filter(|title| !title.is_empty()) {
                Some(title) => format!("{title} {}", professional.name),
                None => professional.name.clone(),
            },
            registration: professional.professional_registration(),
            signature: professional.signature_data.clone().filter(|data| !data.is_empty()),
        },
        title: plan.title.clone(),
        display_id: display_id(plan.id),
        patient_name: plan.patient.name.clone(),
        patient_cpf: plan.patient.cpf.clone().filter(|cpf| !cpf.is_empty()),
        issued_on: now.format("%d/%m/%Y").to_string(),
        generated_at: now.format("%d/%m/%Y %H:%M").to_string(),
        date_line: dates::long(now.date()),
        visual: visual::render(&background, markers),
        service_count: phases.iter().map(|phase| phase.services.len()).sum(),
        phase_count: phases.len(),
        phases,
        total: money(total),
    };

    Ok(Pages {
        body: view("treatment-plans.pdf", &document).render()?.into_string(),
        footer: view("treatment-plans.pdf-footer", &document).render()?.into_string(),
    })
}

/// `orcamento_ana-costa_20261207_143005.pdf`.
fn filename(plan: &TreatmentPlan) -> laravel::Result<String> {
    let slug = plan.patient.name.ascii().slug();
    let slug = if slug.is_empty() { "paciente".to_owned() } else { slug };
    let now = laravel::now().in_tz(legal_time::TIMEZONE)?;

    Ok(format!("orcamento_{slug}_{}.pdf", now.format("%Y%m%d_%H%M%S")))
}

fn phases(markers: &[Value]) -> Vec<Phase> {
    let mut grouped: BTreeMap<i64, Vec<&Value>> = BTreeMap::new();

    for marker in markers.iter().filter(|marker| marker["type"] == "service") {
        grouped
            .entry(marker["phase"].as_i64().unwrap_or(1))
            .or_default()
            .push(marker);
    }

    grouped
        .into_iter()
        .map(|(phase, services)| Phase {
            label: format!("Fase {phase}"),
            color: face_markers::PHASE_COLORS
                .iter()
                .find(|(number, _)| *number == phase)
                .map_or(face_markers::DEFAULT_COLOR, |(_, color)| color),
            total: money(services.iter().filter_map(|service| service["total"].as_i64()).sum()),
            services: services
                .into_iter()
                .map(|service| Service {
                    label: service["label"].as_str().unwrap_or_default().to_owned(),
                    quantity: service["quantity"].as_f64().unwrap_or(1.0).to_string(),
                    unit: service["unit"].as_str().unwrap_or_default().to_owned(),
                    unit_price: money(service["unit_price"].as_i64().unwrap_or_default()),
                    total: money(service["total"].as_i64().unwrap_or_default()),
                })
                .collect(),
        })
        .collect()
}

/// The plan number the PHP app prints: two digits derived from the id, then
/// the id, so `#7` does not read as the seventh plan ever made.
pub fn display_id(id: i64) -> String {
    let prefix = crc32(format!("viso{id}").as_bytes()) % 90 + 10;

    format!("{prefix}{id}")
}

/// PHP's `crc32()`.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;

    for byte in bytes {
        crc ^= u32::from(*byte);

        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }

    !crc
}

fn money(cents: i64) -> String {
    brl(i32::try_from(cents).unwrap_or(i32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_display_id_matches_php() {
        assert_eq!(display_id(1), "461");
        assert_eq!(display_id(7), "697");
        assert_eq!(display_id(42), "6942");
        assert_eq!(display_id(1234), "621234");
    }
}
