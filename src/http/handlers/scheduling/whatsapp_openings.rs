use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;

use super::confirmation::abort_unless_on_agenda;
use crate::models::{Appointment, User};

/// The professional opened the confirmation message on WhatsApp. Opening it
/// says nothing about the patient's answer, so the visit stays unconfirmed.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut appointment: Appointment,
) -> laravel::Result<Redirect> {
    abort_unless_on_agenda(&user, &appointment).await?;

    update!(appointment {
        whatsapp_opened_at: laravel::now(),
    })
    .await?;

    Ok(Redirect::back())
}
