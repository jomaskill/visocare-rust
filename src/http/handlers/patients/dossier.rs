use laravel::auth::Authenticated;
use laravel::http::Streamed;
use laravel::prelude::*;
use laravel::time::Dates;

use crate::actions::dossier::Dossier;
use crate::models::{Patient, User};
use crate::support::legal_time;

/// The patient's records in one ZIP. Archived patients are included: a
/// complaint can arrive years after the last visit.
pub async fn show(Authenticated(user): Authenticated<User>, patient: Patient) -> laravel::Result<Response> {
    laravel::abort_unless(patient.user_id == Some(user.id), 404)?;

    let generated_at = laravel::now().timestamp();
    let filename = format!(
        "dossie_{}_{}.zip",
        patient.name.ascii().slug(),
        generated_at.in_tz(legal_time::TIMEZONE)?.format("%Y%m%d_%H%M%S"),
    );
    let dossier = Dossier::gather(patient, user, generated_at).await?;

    Ok(Streamed::channel(async move |sender| dossier.send(&sender).await)
        .content_type("application/zip")
        .with_headers([
            ("content-disposition", format!("attachment; filename=\"{filename}\"")),
            ("cache-control", "private, no-store, max-age=0".to_owned()),
            ("x-content-type-options", "nosniff".to_owned()),
        ])
        .into_response())
}
