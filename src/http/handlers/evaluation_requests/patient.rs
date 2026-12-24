use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{EvaluationRequest, Patient, PatientContact, User, preference_label};
use crate::support::whatsapp;

/// Registers whoever asked for the evaluation and opens their record, with
/// the request in the contact log. Someone already registered under the same
/// phone and first name is not registered twice.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    evaluation_request: EvaluationRequest,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(evaluation_request.user_id == user.id, 404)?;

    let patient = db::transaction(async |_| {
        let mut request = EvaluationRequest::query()
            .filter(EvaluationRequest::id.eq(evaluation_request.id))
            .filter(EvaluationRequest::waiting_for(user.id))
            .lock_for_update()
            .first_or_fail()
            .await?;

        let patient = match registered(&user, &request).await? {
            Some(patient) => patient,
            None => {
                let slug = Patient::unique_slug(&request.name, &user, None).await?;

                create!(Patient {
                    user: &user,
                    slug: slug,
                    name: &request.name,
                    phone: formatted(&request.phone),
                })
                .await?
            }
        };

        create!(PatientContact {
            patient: &patient,
            body: summary(&request),
        })
        .await?;

        update!(request {
            patient_id: Some(patient.id),
        })
        .await?;

        Ok(patient)
    })
    .await?;

    inertia::flash("toast", "Paciente pronto para agendar.")?;

    Ok(Redirect::to(format!("/patients/{}", patient.id)))
}

async fn registered(user: &User, request: &EvaluationRequest) -> laravel::Result<Option<Patient>> {
    let patients = Patient::query().filter(Patient::for_user(user)).get().await?;

    // Families share a phone, so the first name has to match too.
    Ok(patients.into_iter().find(|patient| {
        patient.phone.as_deref().and_then(whatsapp::usable_digits).as_deref() == Some(&request.phone)
            && first_name(&patient.name) == first_name(&request.name)
    }))
}

fn first_name(name: &str) -> String {
    name.split_whitespace()
        .next()
        .unwrap_or_default()
        .ascii()
        .to_lowercase()
}

/// `(31) 99999-8888`, as the patient form writes it.
fn formatted(digits: &str) -> String {
    match (digits.get(..2), digits.get(2..7), digits.get(7..)) {
        (Some(area), Some(start), Some(end)) => format!("({area}) {start}-{end}"),
        _ => digits.to_owned(),
    }
}

fn summary(request: &EvaluationRequest) -> String {
    let mut lines = vec!["Pediu avaliação pela página “Quanto custa”.".to_owned()];

    if !request.services.is_empty() {
        lines.push(format!("Interesse: {}.", request.services.join(", ")));
    }

    lines.push(format!(
        "Preferência: {}.",
        preference_label(request.preferred_days.as_slice(), request.preferred_period)
    ));

    if let Some(note) = &request.note {
        lines.push(format!("Recado: {note}"));
    }

    lines.join("\n")
}
