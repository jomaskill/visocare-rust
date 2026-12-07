use laravel::auth::Authenticated;
use laravel::inertia::{self, Inertia, ValidationErrors};
use laravel::prelude::*;

use crate::actions::google_calendar;
use crate::models::{GoogleCalendarConnection, User};
use crate::support::google::CalendarError;

/// Recreates the "VisoCare" calendar the professional deleted at Google.
pub async fn store(Authenticated(user): Authenticated<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    let Some(mut connection) = GoogleCalendarConnection::for_user(&user).await? else {
        return Ok(Redirect::back());
    };

    if let Err(error) = google_calendar::recreate(&mut connection, &user).await {
        let message = match error.downcast_ref::<CalendarError>() {
            Some(CalendarError::AccessRevoked(_)) => "O acesso ao Google foi revogado. Reconecte o Google Agenda.",
            Some(CalendarError::RequestFailed(_)) => {
                "Não foi possível recriar o calendário \"VisoCare\". Tente novamente."
            }
            None => return Err(error),
        };

        inertia.with_errors(ValidationErrors::new().with("google_calendar", message));

        return Ok(Redirect::back());
    }

    inertia::flash("toast", "Calendário \"VisoCare\" recriado no Google.")?;

    Ok(Redirect::back())
}
