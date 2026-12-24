use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Patient, Procedure, ProcedureProduct, User, normalized_lot};
use crate::support::whatsapp;

#[laravel::query]
pub struct LotSearch {
    #[validate(max_length(60))]
    pub lote: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Recipient {
    id: i64,
    patient_id: i64,
    patient_name: String,
    /// An archived patient has no page to open, but may still need a call.
    archived: bool,
    product: String,
    lot: String,
    amount: String,
    region: Option<String>,
    date: String,
    whatsapp_url: Option<String>,
}

/// "Rastrear lote": everyone who received a lot, for when a manufacturer or
/// Anvisa recalls it, archived patients included.
pub async fn index(Authenticated(user): Authenticated<User>, Query(search): Query<LotSearch>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Rastrear lote").hidden_from_robots());

    let lot = search.lote.as_deref().map(normalized_lot).filter(|lot| !lot.is_empty());

    let recipients = match &lot {
        Some(lot) => Some(recipients(&user, lot).await?),
        None => None,
    };

    Ok(inertia::render(
        "lots/Index",
        props! {
            lot => lot.unwrap_or_default(),
            recipients,
        },
    ))
}

async fn recipients(user: &User, lot: &str) -> laravel::Result<Vec<Recipient>> {
    let products = ProcedureProduct::query()
        .with(ProcedureProduct::procedure)
        .filter(ProcedureProduct::lot.contains(lot))
        .filter(
            ProcedureProduct::procedure.exists_where(
                Procedure::patient_id.is_in(
                    Patient::query()
                        .filter(Patient::user_id.eq(user.id))
                        .select_column(Patient::id),
                ),
            ),
        )
        .order_by(ProcedureProduct::id.desc())
        .get()
        .await?;

    let patients = Patient::query()
        .filter(Patient::id.is_in(products.iter().map(|product| product.procedure.patient_id)))
        .get()
        .await?;

    Ok(products
        .into_iter()
        .filter_map(|product| {
            let patient = patients
                .iter()
                .find(|patient| patient.id == product.procedure.patient_id)?;

            Some(Recipient {
                id: product.id,
                patient_id: patient.id,
                patient_name: patient.name.clone(),
                archived: patient.deleted_at.is_some(),
                date: product.procedure.procedure_date.strftime("%d/%m/%Y").to_string(),
                product: product.name,
                lot: product.lot,
                amount: product.amount,
                region: product.region,
                whatsapp_url: patient
                    .phone
                    .as_deref()
                    .and_then(whatsapp::usable_digits)
                    .map(|digits| whatsapp::url(&digits, whatsapp::GREETING)),
            })
        })
        .collect())
}
