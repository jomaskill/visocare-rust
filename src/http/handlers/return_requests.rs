use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::civil;
use serde::Serialize;

use crate::models::{Patient, ReturnRequest, User};
use crate::support::{dates, whatsapp};

/// A patient waiting for a visit, as the dashboard lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaitingReturn {
    id: i64,
    patient_id: i64,
    patient_name: String,
    category: &'static str,
    category_label: &'static str,
    preference: String,
    note: Option<String>,
    /// `4 de agosto`.
    requested_on: Option<String>,
    /// The day the booking dialog opens on: the expected return, or today
    /// once that has passed.
    schedule_on: civil::Date,
    whatsapp_url: Option<String>,
}

/// The longest waiting come first.
pub async fn waiting(user: &User, today: civil::Date) -> laravel::Result<Vec<WaitingReturn>> {
    ReturnRequest::query()
        .with(ReturnRequest::patient)
        .filter(ReturnRequest::open())
        .filter(ReturnRequest::patient.exists_where(Patient::for_user(user)))
        .order_by(ReturnRequest::id)
        .get()
        .await?
        .into_iter()
        .map(|request| {
            Ok(WaitingReturn {
                id: request.id,
                patient_id: request.patient_id,
                patient_name: request.patient.name.clone(),
                category: request.category.value(),
                category_label: request.category.label(),
                preference: request.preference_label(),
                note: request.note.clone(),
                requested_on: request.requested_on()?.map(dates::day_and_month),
                schedule_on: request.expected_return.max(today),
                whatsapp_url: request
                    .patient
                    .phone
                    .as_deref()
                    .and_then(whatsapp::usable_digits)
                    .map(|digits| whatsapp::url(&digits, whatsapp::GREETING)),
            })
        })
        .collect()
}

/// Takes the request off the list without booking. The patient can ask again.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    mut return_request: ReturnRequest,
) -> laravel::Result<Redirect> {
    let patient = Patient::find_or_fail(return_request.patient_id).await?;
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    update!(return_request {
        dismissed_at: Some(laravel::now()),
    })
    .await?;

    inertia::flash("toast", "Pedido dispensado.")?;

    Ok(Redirect::back())
}
