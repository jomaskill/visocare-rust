use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Value, json};

use crate::http::handlers::patients;
use crate::models::{Patient, ServiceCatalogItem, TreatmentPlan, TreatmentPlanStatus, User};
use crate::support::{dates, face_markers, legal_time, storage};

pub mod copies;
pub mod links;
pub mod pdf;
pub mod public_view;
pub mod status;

#[laravel::query]
#[derive(Serialize)]
pub struct PlanFilters {
    #[validate(max_length(100))]
    pub busca: Option<String>,
    pub status: Option<TreatmentPlanStatus>,
}

/// Which patient a new plan is for, as the list's patient picker sends it.
#[laravel::query]
pub struct NewPlanFor {
    pub paciente: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewPlan {
    #[validate(required.message("É obrigatória a indicação de um valor para o campo :attribute."))]
    pub patient_id: i64,
    #[validate(
        required.message("É obrigatória a indicação de um valor para o campo título."),
        max_length(255).message("O campo título não deve conter mais de 255 caracteres."),
    )]
    pub title: String,
    #[validate(
        image.message("O campo foto do paciente deve conter uma imagem."),
        max_kilobytes(10240).message("O campo foto do paciente não deve ter um tamanho superior a 10240 quilobytes."),
    )]
    pub background_photo: Option<UploadedFile>,
    /// The pad's objects as JSON text, since the form also carries a file.
    #[validate(json.message("O campo :attribute deve conter um JSON válido."))]
    pub markers: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlanRow {
    id: i64,
    patient_name: String,
    title: String,
    total: String,
    status: TreatmentPlanStatus,
    status_label: &'static str,
    created_on: Option<String>,
    whatsapp_message: String,
    public_url: Option<String>,
    /// What the patient did with the link, for a plan that was shared.
    activity: Option<String>,
}

/// Plans of archived patients stay out: the PHP list loads the patient
/// without trashed rows and cannot render them...
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<PlanFilters>,
) -> laravel::Result<Page> {
    head::merge(Head::new().title("Orçamentos Visuais").hidden_from_robots());

    let search = filters.busca.as_deref().map(str::trim).filter(|term| !term.is_empty());

    let plans = TreatmentPlan::query()
        .with(TreatmentPlan::patient)
        .with(TreatmentPlan::answer)
        .filter(TreatmentPlan::for_user(&user))
        .filter(TreatmentPlan::patient.exists_where(Patient::deleted_at.is_null()))
        .filter(search.map(TreatmentPlan::matching))
        .filter(filters.status.map(|status| TreatmentPlan::status.eq(status)))
        .order_by(TreatmentPlan::created_at.desc())
        .order_by(TreatmentPlan::id.desc())
        .paginate(15)
        .await?
        .appends(&filters)
        .map(row);

    let patients: Vec<_> = Patient::query()
        .filter(Patient::for_user(&user))
        .order_by(Patient::name)
        .order_by(Patient::id)
        .get()
        .await?
        .into_iter()
        .map(|patient| json!({ "id": patient.id, "name": patient.name }))
        .collect();

    Ok(inertia::render(
        "treatment-plans/Index",
        props! {
            plans,
            filters => props! {
                search => search.unwrap_or_default(),
                status => filters.status,
            },
            statuses => TreatmentPlanStatus::ALL.map(|status| json!({ "value": status, "label": status.label() })),
            hasPatients => !patients.is_empty(),
            patients,
        },
    ))
}

/// The marking pad starts on the face drawing; the patient's photo, once
/// chosen, is offered as the other background.
pub async fn create(
    Authenticated(user): Authenticated<User>,
    Query(target): Query<NewPlanFor>,
) -> laravel::Result<Page> {
    let patient = Patient::find_or_fail(target.paciente.unwrap_or_default()).await?;
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    head::merge(Head::new().title("Novo Orçamento Visual").hidden_from_robots());

    Ok(inertia::render(
        "treatment-plans/Create",
        props! {
            patient => props! {
                id => patient.id,
                name => patient.name.clone(),
            },
            defaultTitle => format!("Plano de Tratamento - {}", patient.name),
            catalog => catalog(&user).await?,
            phaseColors => face_markers::PHASE_COLORS.map(|(phase, color)| json!({ "phase": phase, "color": color })),
            textColors => face_markers::text_colors(),
            inks => face_markers::INK_COLORS,
        },
    ))
}

/// The price is always worked out here from the cleaned markers, never
/// taken from the browser.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewPlan>,
) -> laravel::Result<Redirect> {
    let patient = Patient::find_or_fail(input.patient_id).await?;
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    let markers = markers_from(input.markers.as_deref(), &[]);
    let Ok(total_price) = i32::try_from(face_markers::total(&markers)) else {
        invalid!(markers => "O total do orçamento passa do valor máximo permitido.");
    };

    let background = match &input.background_photo {
        Some(photo) => Some(storage::upload_treatment_plan_background(&photo.bytes().await?, &user, &patient).await?),
        None => None,
    };

    create!(TreatmentPlan {
        patient: &patient,
        user: &user,
        title: input.title,
        background_image_path: background.map(|photo| photo.storage_path),
        markers: Value::Array(markers),
        total_price: total_price,
        status: TreatmentPlanStatus::Draft,
    })
    .await?;

    inertia::flash("toast", "Orçamento visual criado!")?;

    Ok(redirect!(patients::show, &patient))
}

/// No tool places an image, so the only one accepted is a drawing already
/// stored on the plan under the same id, with its stored bytes: the browser
/// cannot smuggle its own `src` in.
fn markers_from(text: Option<&str>, stored: &[Value]) -> Vec<Value> {
    let objects = match text.map(serde_json::from_str::<Value>) {
        Some(Ok(Value::Array(objects))) => objects,
        _ => return Vec::new(),
    };

    let placeable: Vec<_> = objects
        .into_iter()
        .filter(Value::is_object)
        .filter_map(|object| match object["type"] == "image" {
            true => stored_image(stored, &object["id"]),
            false => Some(object),
        })
        .collect();

    face_markers::normalize(&placeable)
}

fn stored_image(stored: &[Value], id: &Value) -> Option<Value> {
    let id = id_text(id);

    stored
        .iter()
        .find(|existing| existing["type"] == "image" && id_text(&existing["id"]) == id)
        .map(|existing| json!({ "id": id, "type": "image", "src": existing["src"] }))
}

fn id_text(id: &Value) -> String {
    match id {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

async fn catalog(user: &User) -> laravel::Result<Vec<Value>> {
    Ok(user
        .catalog_items()
        .order_by(ServiceCatalogItem::sort_order)
        .order_by(ServiceCatalogItem::name)
        .get()
        .await?
        .into_iter()
        .map(|item| json!({ "name": item.name, "unit": item.unit, "defaultPrice": item.default_price }))
        .collect())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    treatment_plan: TreatmentPlan,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(treatment_plan.is_owned_by(&user), 404)?;

    treatment_plan.delete().await?;

    inertia::flash("toast", "Orçamento removido.")?;

    Ok(Redirect::back())
}

fn row(plan: TreatmentPlan) -> PlanRow {
    let total = plan.formatted_total();

    PlanRow {
        whatsapp_message: format!(
            "Olá {}! Preparei um orçamento personalizado para você: *{}* no valor de *{total}*. Gostaria de conversar sobre o plano de tratamento? 😊",
            plan.patient.name, plan.title
        ),
        created_on: plan
            .created_at
            .and_then(|moment| moment.in_tz(legal_time::TIMEZONE).ok())
            .map(|local| local.strftime("%d/%m/%Y").to_string()),
        public_url: plan.public_token.as_deref().map(public_url),
        activity: activity(&plan),
        id: plan.id,
        patient_name: plan.patient.name.clone(),
        title: plan.title,
        total,
        status: plan.status,
        status_label: plan.status.label(),
    }
}

/// Tells a patient who never opened the quote from one who read it and went
/// quiet.
fn activity(plan: &TreatmentPlan) -> Option<String> {
    let day = |moment: Timestamp| {
        moment
            .in_tz(legal_time::TIMEZONE)
            .ok()
            .map(|local| dates::short(local.date()))
    };
    let answer = plan.answer.as_ref();

    match plan.status {
        TreatmentPlanStatus::Approved => answer
            .and_then(|answer| answer.accepted_at)
            .and_then(day)
            .map(|day| format!("Aceito pelo paciente em {day}")),
        TreatmentPlanStatus::Sent if plan.public_token.is_some() => {
            Some(match answer.and_then(|answer| answer.last_opened_at).and_then(day) {
                Some(day) => format!("Aberto em {day}, sem resposta"),
                None => "Ainda não aberto".to_owned(),
            })
        }
        _ => None,
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct PlanChanges {
    #[validate(
        required.message("É obrigatória a indicação de um valor para o campo título."),
        max_length(255).message("O campo título não deve conter mais de 255 caracteres."),
    )]
    pub title: String,
    #[validate(
        image.message("O campo foto do paciente deve conter uma imagem."),
        max_kilobytes(10240).message("O campo foto do paciente não deve ter um tamanho superior a 10240 quilobytes."),
    )]
    pub background_photo: Option<UploadedFile>,
    #[serde(default)]
    pub remove_background: bool,
    /// The pad's objects as JSON text, since the form also carries a file.
    #[validate(json.message("O campo :attribute deve conter um JSON válido."))]
    pub markers: Option<String>,
}

/// Backgrounds under this folder were saved on the PHP server's own disk
/// before the bucket existed, so this app can neither show nor delete them.
const LEGACY_BACKGROUND_FOLDER: &str = "treatment-plans/";

/// Like the PHP page, this opens any of the professional's plans, archived
/// patient or not.
pub async fn edit(
    Authenticated(user): Authenticated<User>,
    mut treatment_plan: TreatmentPlan,
) -> laravel::Result<Page> {
    laravel::abort_unless(treatment_plan.is_owned_by(&user), 404)?;

    treatment_plan.load(TreatmentPlan::patient).await?;

    head::merge(Head::new().title("Editar Orçamento Visual").hidden_from_robots());

    let background_url = match background_on_r2(&treatment_plan) {
        Some(path) => Some(storage::photo_link(path).await?),
        None => None,
    };

    Ok(inertia::render(
        "treatment-plans/Edit",
        props! {
            patient => props! {
                id => treatment_plan.patient.id,
                name => treatment_plan.patient.name.clone(),
            },
            plan => props! {
                id => treatment_plan.id,
                title => treatment_plan.title.clone(),
                markers => treatment_plan.markers.clone(),
                backgroundUrl => background_url,
                sent => treatment_plan.status == TreatmentPlanStatus::Sent,
                publicUrl => treatment_plan.public_token.as_deref().map(public_url),
            },
            catalog => catalog(&user).await?,
            phaseColors => face_markers::PHASE_COLORS.map(|(phase, color)| json!({ "phase": phase, "color": color })),
            textColors => face_markers::text_colors(),
            inks => face_markers::INK_COLORS,
        },
    ))
}

/// A new photo replaces the old one, whose file is deleted once no other
/// plan (a copy shares its original's background) still draws on it.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut treatment_plan: TreatmentPlan,
    Valid(input): Valid<PlanChanges>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(treatment_plan.is_owned_by(&user), 404)?;

    let stored = treatment_plan.markers.as_array().cloned().unwrap_or_default();
    let markers = markers_from(input.markers.as_deref(), &stored);
    let Ok(total_price) = i32::try_from(face_markers::total(&markers)) else {
        invalid!(markers => "O total do orçamento passa do valor máximo permitido.");
    };

    let patient = Patient::find_or_fail(treatment_plan.patient_id).await?;
    let previous = treatment_plan.background_image_path.clone();

    let background = match &input.background_photo {
        Some(photo) => Some(
            storage::upload_treatment_plan_background(&photo.bytes().await?, &user, &patient)
                .await?
                .storage_path,
        ),
        None if input.remove_background => None,
        None => previous.clone(),
    };

    update!(treatment_plan {
        title: input.title,
        background_image_path: background.clone(),
        markers: Value::Array(markers),
        total_price: total_price,
    })
    .await?;

    if let Some(previous) = previous.filter(|path| Some(path) != background.as_ref()) {
        forget_background(&previous).await?;
    }

    inertia::flash("toast", "Orçamento atualizado!")?;

    Ok(redirect!(patients::show, &patient))
}

fn background_on_r2(plan: &TreatmentPlan) -> Option<&str> {
    plan.background_image_path
        .as_deref()
        .filter(|path| !path.starts_with(LEGACY_BACKGROUND_FOLDER))
}

async fn forget_background(path: &str) -> laravel::Result<()> {
    let still_used = TreatmentPlan::query()
        .filter(TreatmentPlan::background_image_path.eq(path))
        .exists()
        .await?;

    if still_used || path.starts_with(LEGACY_BACKGROUND_FOLDER) {
        return Ok(());
    }

    if let Err(error) = storage::delete_photo(path).await {
        tracing::warn!(%error, path, "could not delete a treatment plan background from storage");
    }

    Ok(())
}

fn public_url(token: &str) -> String {
    laravel::url::to(&format!("/orcamento/{token}"))
}
