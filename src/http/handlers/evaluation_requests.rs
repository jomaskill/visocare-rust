use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{EvaluationRequest, User, preference_label};
use crate::support::legal_time::TIMEZONE;
use crate::support::{dates, whatsapp};

pub mod patient;

/// Someone waiting for an evaluation, as the dashboard lists them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaitingEvaluation {
    id: i64,
    name: String,
    services: String,
    preference: String,
    note: Option<String>,
    asked_on: Option<String>,
    whatsapp_url: String,
}

/// The longest waiting come first.
pub async fn waiting(user: &User) -> laravel::Result<Vec<WaitingEvaluation>> {
    EvaluationRequest::query()
        .filter(EvaluationRequest::waiting_for(user.id))
        .order_by(EvaluationRequest::created_at)
        .order_by(EvaluationRequest::id)
        .get()
        .await?
        .into_iter()
        .map(|request| {
            Ok(WaitingEvaluation {
                id: request.id,
                services: services(&request),
                preference: preference_label(request.preferred_days.as_slice(), request.preferred_period),
                asked_on: request
                    .created_at
                    .map(|moment| moment.in_tz(TIMEZONE))
                    .transpose()?
                    .map(|local| dates::day_and_month(local.date())),
                whatsapp_url: whatsapp::url(&request.phone, whatsapp::GREETING),
                name: request.name,
                note: request.note,
            })
        })
        .collect()
}

fn services(request: &EvaluationRequest) -> String {
    if request.services.is_empty() {
        return "Avaliação".to_owned();
    }

    request.services.join(", ")
}

/// Takes the request off the waiting list.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    mut evaluation_request: EvaluationRequest,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(evaluation_request.user_id == user.id, 404)?;

    update!(evaluation_request {
        dismissed_at: Some(laravel::now()),
    })
    .await?;

    inertia::flash("toast", "Pedido dispensado.")?;

    Ok(Redirect::back())
}
