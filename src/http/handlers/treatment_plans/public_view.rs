use std::collections::BTreeMap;

use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::models::{Patient, TreatmentPlan};
use crate::support::money::brl;
use crate::support::{face_markers, storage};

/// Backgrounds uploaded before the move to R2 sit on the PHP app's own disk,
/// which this app cannot reach; those plans fall back to the face drawing.
const LEGACY_BACKGROUND_PREFIX: &str = "treatment-plans/";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Phase {
    phase: i64,
    color: &'static str,
    total: String,
    services: Vec<Service>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Service {
    id: String,
    label: String,
    quantity: String,
    unit: String,
    unit_price: String,
    total: String,
}

/// The orçamento the patient opens from a shared link: no account, only the
/// token. Plans of archived patients stay hidden, as they do in the list.
pub async fn show(Params(token): Params<String>) -> laravel::Result<Page> {
    let plan = TreatmentPlan::query()
        .with(TreatmentPlan::patient)
        .filter(TreatmentPlan::public_token.eq(token.as_str()))
        .filter(TreatmentPlan::patient.exists_where(Patient::deleted_at.is_null()))
        .first_or_fail()
        .await?;

    head::merge(Head::new().title("Meu Orçamento").hidden_from_robots());

    let markers = face_markers::normalize(plan.markers.as_array().map(Vec::as_slice).unwrap_or_default());
    let phases = phases(&markers);
    let service_count: usize = phases.iter().map(|phase| phase.services.len()).sum();

    let background_url = match plan.background_image_path.as_deref() {
        Some(path) if !path.is_empty() && !path.starts_with(LEGACY_BACKGROUND_PREFIX) => {
            Some(storage::photo_link(path).await?)
        }
        _ => None,
    };

    Ok(inertia::render(
        "treatment-plans/PublicView",
        props! {
            title => &plan.title,
            patientName => &plan.patient.name,
            backgroundUrl => background_url,
            markers,
            phaseColors => face_markers::PHASE_COLORS.map(|(phase, color)| json!({ "phase": phase, "color": color })),
            phases,
            serviceCount => service_count,
            total => plan.formatted_total(),
        },
    ))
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
            phase,
            color: phase_color(phase),
            total: money(services.iter().filter_map(|service| service["total"].as_i64()).sum()),
            services: services.into_iter().map(service).collect(),
        })
        .collect()
}

fn service(marker: &Value) -> Service {
    Service {
        id: marker["id"].as_str().unwrap_or_default().to_owned(),
        label: marker["label"].as_str().unwrap_or_default().to_owned(),
        quantity: marker["quantity"].as_f64().unwrap_or(1.0).to_string(),
        unit: marker["unit"].as_str().unwrap_or_default().to_owned(),
        unit_price: money(marker["unit_price"].as_i64().unwrap_or_default()),
        total: money(marker["total"].as_i64().unwrap_or_default()),
    }
}

fn phase_color(phase: i64) -> &'static str {
    face_markers::PHASE_COLORS
        .iter()
        .find(|(number, _)| *number == phase)
        .map_or("#4a90d9", |(_, color)| color)
}

fn money(cents: i64) -> String {
    brl(i32::try_from(cents).unwrap_or(i32::MAX))
}
