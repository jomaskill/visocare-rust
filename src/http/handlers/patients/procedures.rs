use laravel::auth::Authenticated;
use laravel::db;
use laravel::head::{self, Head};
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::scheduling;
use crate::http::handlers::patients;
use crate::http::handlers::patients::photos;
use crate::models::{
    Appointment, Patient, PatientFollowUpStatus, PaymentMethod, PhotoLabel, Procedure, ProcedureCategory,
    ProcedurePhoto, User,
};
use crate::support::returns::ReturnIntervals;
use crate::support::{dates, face_markers, legal_time, money, procedure_agreements, storage};

/// The new-procedure form: its details step and the photos step.
#[laravel::input]
#[validate(authenticated)]
pub struct NewProcedure {
    #[validate(max_length(255).message("O título deve ter no máximo 255 caracteres."))]
    pub title: Option<String>,
    #[validate(
        required.message("Selecione a categoria do procedimento."),
        invalid = "Selecione uma categoria válida.",
    )]
    pub category: ProcedureCategory,
    #[validate(
        required.message("Informe a data do procedimento."),
        invalid = "Informe uma data válida.",
    )]
    pub procedure_date: civil::Date,
    #[validate(regex(
        r"\A(?:R\$\s*)?(?:\d+(?:,\d{1,2})?|\d{1,3}(?:\.\d{3})+(?:,\d{1,2})?|\d+\.\d{1,2})\z"
    )
    .message("O formato do valor para o campo preço é inválido."))]
    pub price: Option<String>,
    #[validate(invalid = "Selecione uma forma de pagamento válida.")]
    pub payment_method: Option<PaymentMethod>,
    #[serde(default)]
    pub paid: bool,
    #[validate(max_length(5000).message("A descrição deve ter no máximo 5000 caracteres."))]
    pub description: Option<String>,
    #[validate(
        max_items(20).message("O campo :attribute não deve conter mais de :max elementos."),
        image.message("Envie apenas imagens (JPEG, PNG ou WebP)."),
        max_kilobytes(20480).message("Cada foto pode ter no máximo 20 MB."),
    )]
    pub photos: Option<Vec<UploadedFile>>,
    pub labels: Option<Vec<PhotoLabel>>,
    /// The marking pad's objects as JSON text, since the form also carries files.
    #[validate(json.message("O campo :attribute deve conter um JSON válido."))]
    pub markers: Option<String>,
    /// The visit this procedure was performed at, when recorded from the agenda.
    pub appointment_id: Option<i64>,
}

/// What the wizard's return step previews. The page asks for it with a
/// partial reload once the details are filled in.
#[laravel::query]
pub struct ReturnPreview {
    pub category: Option<ProcedureCategory>,
    pub procedure_date: Option<civil::Date>,
}

pub async fn create(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    Query(preview): Query<ReturnPreview>,
) -> laravel::Result<Page> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    form(user, patient, preview, None)
}

/// The wizard, prefilled from the visit the procedure is recorded for when
/// there is one.
pub fn form(
    user: User,
    patient: Patient,
    preview: ReturnPreview,
    appointment: Option<&Appointment>,
) -> laravel::Result<Page> {
    head::merge(Head::new().title("Novo Procedimento").hidden_from_robots());

    let today = laravel::now().in_tz(legal_time::TIMEZONE)?.date();

    Ok(inertia::render(
        "procedures/Create",
        props! {
            patient => props! {
                id => patient.id,
                name => patient.name,
            },
            today => today.to_string(),
            appointment => appointment.map(|appointment| json!({
                "id": appointment.id,
                "procedure_date": appointment.scheduled_on.to_string(),
                "category": appointment.category,
            })),
            categories => ProcedureCategory::ALL.map(|category| json!({ "value": category, "label": category.label() })),
            agreementCategories => ProcedureCategory::ALL
                .into_iter()
                .filter(|category| procedure_agreements::document_view(*category).is_some())
                .collect::<Vec<_>>(),
            paymentMethods => PaymentMethod::ALL.map(|method| json!({ "value": method, "label": method.label() })),
            inks => face_markers::INK_COLORS,
            expectedReturn => inertia::optional(async move || expected_return(user.id, preview).await),
        },
    ))
}

/// The professional's own interval for the category, written out; `None`
/// when the category is not tracked or the details are incomplete.
async fn expected_return(user_id: i64, preview: ReturnPreview) -> laravel::Result<Option<String>> {
    let (Some(category), Some(performed_on)) = (preview.category, preview.procedure_date) else {
        return Ok(None);
    };

    Ok(ReturnIntervals::for_user(user_id)
        .await?
        .expected_return(category, performed_on)
        .map(dates::spelled_out))
}

/// Recording a procedure starts the patient's follow-up cycle over and puts
/// it on the agenda, at the visit it came from or as a walk-in. Photos
/// are stored after the procedure exists; one that fails is logged and
/// skipped, as on the Livewire page.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut patient: Patient,
    Valid(input): Valid<NewProcedure>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    let price = price_in_cents(input.price.as_deref())?;
    let title = input
        .title
        .map(|title| title.trim().to_string())
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| input.category.label().to_string());

    let markers = input.markers.as_deref().map(|text| marking(text, None, &[]));

    let procedure = db::transaction(async |_| {
        let procedure = create!(Procedure {
            patient: &patient,
            title: title,
            category: input.category,
            description: input.description,
            price: price,
            payment_method: input.payment_method,
            paid_at: input.paid.then(laravel::now),
            procedure_date: input.procedure_date,
            markers: markers,
        })
        .await?;

        update!(patient {
            follow_up_status: PatientFollowUpStatus::AContatar
        })
        .await?;

        scheduling::link_procedure(&procedure, &patient, input.appointment_id, &user).await?;

        Ok(procedure)
    })
    .await?;

    if let Some(photos) = &input.photos {
        photos::store_each(photos, input.labels.as_deref(), &user, &patient, &procedure).await;
    }

    inertia::flash("toast", "Procedimento registrado com sucesso!")?;

    Ok(redirect!(patients::show, &patient))
}

/// The edit form. Unlike a new procedure, the title may not be left blank.
#[laravel::input]
#[validate(authenticated)]
pub struct ProcedureChanges {
    #[validate(
        required.message("Informe o título do procedimento."),
        max_length(255).message("O título deve ter no máximo 255 caracteres."),
    )]
    pub title: String,
    #[validate(
        required.message("Selecione a categoria do procedimento."),
        invalid = "Selecione uma categoria válida.",
    )]
    pub category: ProcedureCategory,
    #[validate(
        required.message("Informe a data do procedimento."),
        invalid = "Informe uma data válida.",
    )]
    pub procedure_date: civil::Date,
    #[validate(regex(
        r"\A(?:R\$\s*)?(?:\d+(?:,\d{1,2})?|\d{1,3}(?:\.\d{3})+(?:,\d{1,2})?|\d+\.\d{1,2})\z"
    )
    .message("O formato do valor para o campo preço é inválido."))]
    pub price: Option<String>,
    #[validate(invalid = "Selecione uma forma de pagamento válida.")]
    pub payment_method: Option<PaymentMethod>,
    #[serde(default)]
    pub paid: bool,
    #[validate(max_length(5000).message("A descrição deve ter no máximo 5000 caracteres."))]
    pub description: Option<String>,
    #[validate(
        max_items(20).message("O campo :attribute não deve conter mais de :max elementos."),
        image.message("Envie apenas imagens (JPEG, PNG ou WebP)."),
        max_kilobytes(20480).message("Cada foto pode ter no máximo 20 MB."),
    )]
    pub photos: Option<Vec<UploadedFile>>,
    pub labels: Option<Vec<PhotoLabel>>,
    /// The marking pad's objects as JSON text, since the form also carries files.
    #[validate(json.message("O campo :attribute deve conter um JSON válido."))]
    pub markers: Option<String>,
}

/// A stored photo as the edit page lists it, oldest first.
#[derive(Serialize)]
struct ExistingPhoto {
    id: i64,
    url: String,
    label: PhotoLabel,
    name: &'static str,
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    procedure: Procedure,
) -> laravel::Result<Page> {
    laravel::abort_unless(patient.is_active_for(&user) && procedure.patient_id == patient.id, 404)?;

    head::merge(Head::new().title("Editar Procedimento").hidden_from_robots());

    let markers = editor_markers(&procedure);

    let mut photos = Vec::new();

    for photo in procedure.photos().order_by(ProcedurePhoto::id).get().await? {
        photos.push(ExistingPhoto {
            url: storage::photo_link(&photo.storage_path).await?,
            id: photo.id,
            label: photo.label,
            name: photo.label.label(),
        });
    }

    Ok(inertia::render(
        "procedures/Edit",
        props! {
            patient => props! {
                id => patient.id,
                name => patient.name,
            },
            procedure => props! {
                id => procedure.id,
                title => procedure.title,
                category => procedure.category,
                procedure_date => procedure.procedure_date.to_string(),
                price => procedure.price.map(money::input_from).unwrap_or_default(),
                payment_method => procedure.payment_method,
                paid => procedure.paid_at.is_some(),
                description => procedure.description.unwrap_or_default(),
            },
            photos,
            markers,
            categories => ProcedureCategory::ALL.map(|category| json!({ "value": category, "label": category.label() })),
            paymentMethods => PaymentMethod::ALL.map(|method| json!({ "value": method, "label": method.label() })),
            inks => face_markers::INK_COLORS,
        },
    ))
}

/// An already-paid procedure keeps the day the money arrived, so editing it
/// never re-books an old payment into this month. New photos are stored once
/// the details are saved, as on the Livewire page.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    mut procedure: Procedure,
    Valid(input): Valid<ProcedureChanges>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user) && procedure.patient_id == patient.id, 404)?;

    let title = input.title.trim().to_string();

    if title.is_empty() {
        invalid!(title => "Informe o título do procedimento.");
    }

    let price = price_in_cents(input.price.as_deref())?;
    let paid_at = match input.paid {
        true => Some(procedure.paid_at.unwrap_or_else(|| laravel::now().timestamp())),
        false => None,
    };
    let markers = match input.markers.as_deref() {
        Some(text) => Some(marking(
            text,
            procedure.face_drawing_data.as_deref(),
            &stored_markers(&procedure),
        )),
        None => procedure.markers.clone(),
    };

    update!(procedure {
        title: title,
        category: input.category,
        description: input.description,
        price: price,
        payment_method: input.payment_method,
        paid_at: paid_at,
        procedure_date: input.procedure_date,
        markers: markers,
    })
    .await?;

    if let Some(photos) = &input.photos {
        photos::store_each(photos, input.labels.as_deref(), &user, &patient, &procedure).await;
    }

    inertia::flash("toast", "Procedimento atualizado!")?;

    Ok(redirect!(patients::show, &patient))
}

/// What the pad mounts: the stored objects, or until there are any, the
/// procedure's old raster drawing as a single image object. Never both.
fn editor_markers(procedure: &Procedure) -> Value {
    if let Some(markers) = &procedure.markers {
        return markers.clone();
    }

    match procedure.face_drawing_data.as_deref() {
        Some(src) if !src.trim().is_empty() => json!([face_markers::legacy_image(src)]),
        _ => json!([]),
    }
}

fn stored_markers(procedure: &Procedure) -> Vec<Value> {
    procedure
        .markers
        .as_ref()
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// The PHP app's `SaveProcedureMarking`. The pad never sends an image's
/// bytes back, so an `image` object keeps only bytes the server already
/// has: the old raster under the legacy id, or an image stored on the
/// procedure under the same id. Any other image is dropped.
fn marking(text: &str, legacy: Option<&str>, stored: &[Value]) -> Value {
    let objects = match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(objects)) => objects,
        _ => Vec::new(),
    };

    let resolved: Vec<_> = objects
        .into_iter()
        .filter(Value::is_object)
        .filter_map(|object| match object["type"] == "image" {
            true => image_with_server_bytes(&id_text(&object["id"]), legacy, stored),
            false => Some(object),
        })
        .collect();

    Value::Array(face_markers::normalize(&resolved))
}

fn image_with_server_bytes(id: &str, legacy: Option<&str>, stored: &[Value]) -> Option<Value> {
    if id == face_markers::LEGACY_IMAGE_ID
        && let Some(src) = legacy.filter(|src| !src.trim().is_empty())
    {
        return Some(face_markers::legacy_image(src));
    }

    stored
        .iter()
        .find(|existing| existing["type"] == "image" && id_text(&existing["id"]) == id)
        .map(|existing| json!({ "id": id, "type": "image", "src": existing["src"].as_str().unwrap_or_default() }))
}

/// PHP's `(string)` of an id as the browser sends it.
fn id_text(id: &Value) -> String {
    match id {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(true) => "1".to_string(),
        _ => String::new(),
    }
}

/// The price column holds a 32-bit count of cents.
fn price_in_cents(price: Option<&str>) -> laravel::Result<Option<i32>> {
    let Some(price) = price else {
        return Ok(None);
    };

    match money::cents_from(price) {
        Some(cents) => Ok(Some(cents)),
        None => invalid!(price => "Informe um valor de até R$ 21.474.836,47."),
    }
}

/// Photos and returns go with it, through the foreign keys' cascade. The photo
/// files go first: once the rows are gone nothing records where the files are,
/// so if one cannot be deleted the procedure stays and can be removed again.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    procedure: Procedure,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user) && procedure.patient_id == patient.id, 404)?;

    if let Err(error) = delete_photo_files(&procedure).await {
        tracing::error!(%error, procedure_id = procedure.id, "could not delete a procedure's photos from storage");
        inertia::flash("toast", "Não foi possível remover o procedimento. Tente novamente.")?;

        return Ok(Redirect::back());
    }

    procedure.delete().await?;

    inertia::flash("toast", "Procedimento removido.")?;

    Ok(Redirect::back())
}

async fn delete_photo_files(procedure: &Procedure) -> laravel::Result<()> {
    for photo in procedure.photos().order_by(ProcedurePhoto::id).get().await? {
        if !photo.storage_path.trim().is_empty() {
            storage::delete_photo(&photo.storage_path).await?;
        }
    }

    Ok(())
}
