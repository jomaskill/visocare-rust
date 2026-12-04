use laravel::auth::Authenticated;
use laravel::db;
use laravel::head::{self, Head};
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::patients;
use crate::http::handlers::patients::photos;
use crate::models::{Patient, PatientFollowUpStatus, PaymentMethod, PhotoLabel, Procedure, ProcedureCategory, User};
use crate::support::{legal_time, money};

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
        max_items(20),
        image.message("Envie apenas imagens (JPEG, PNG ou WebP)."),
        max_kilobytes(20480).message("Cada foto pode ter no máximo 20 MB."),
    )]
    pub photos: Option<Vec<UploadedFile>>,
    pub labels: Option<Vec<PhotoLabel>>,
}

pub async fn create(Authenticated(user): Authenticated<User>, patient: Patient) -> laravel::Result<Page> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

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
            categories => ProcedureCategory::ALL.map(|category| json!({ "value": category, "label": category.label() })),
            paymentMethods => PaymentMethod::ALL.map(|method| json!({ "value": method, "label": method.label() })),
        },
    ))
}

/// Recording a procedure starts the patient's follow-up cycle over. Photos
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
        })
        .await?;

        update!(patient {
            follow_up_status: PatientFollowUpStatus::AContatar
        })
        .await?;

        Ok(procedure)
    })
    .await?;

    if let Some(photos) = &input.photos {
        photos::store_each(photos, input.labels.as_deref(), &user, &patient, &procedure).await;
    }

    inertia::flash("toast", "Procedimento registrado com sucesso!")?;

    Ok(redirect!(patients::show, &patient))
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

/// Photos and returns go with it, through the foreign keys' cascade.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    procedure: Procedure,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user) && procedure.patient_id == patient.id, 404)?;

    procedure.delete().await?;

    inertia::flash("toast", "Procedimento removido.")?;

    Ok(Redirect::back())
}
