use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::time::civil;
use serde_json::{Value, json};

use crate::models::{Appointment, User};

/// The slot the appointment dialog is about to book. Anything missing or
/// malformed just means there is nothing to warn about yet.
#[laravel::query]
pub struct Slot {
    pub scheduled_on: Option<civil::Date>,
    pub starts_at: Option<String>,
    pub duration_minutes: Option<i64>,
    /// The visit being edited, which never clashes with itself.
    pub appointment: Option<i64>,
}

/// The warning the dialog shows while the professional picks a time that
/// another visit already holds. Saving still goes ahead.
pub async fn show(Authenticated(user): Authenticated<User>, Query(slot): Query<Slot>) -> laravel::Result<Json<Value>> {
    let Some(clash) = clash(&user, &slot).await? else {
        return Ok(Json(json!({ "warning": null })));
    };

    Ok(Json(json!({
        "warning": format!(
            "Este horário já tem outro agendamento ({}, {}). Deseja continuar mesmo assim?",
            clash.patient.name,
            clash.local_time()?.unwrap_or_default(),
        ),
    })))
}

async fn clash(user: &User, slot: &Slot) -> laravel::Result<Option<Appointment>> {
    let (Some(date), Some(time), Some(duration)) = (
        slot.scheduled_on,
        slot.starts_at.as_deref(),
        slot.duration_minutes.filter(|minutes| (5..=720).contains(minutes)),
    ) else {
        return Ok(None);
    };

    let Ok(time) = civil::Time::strptime("%H:%M", time) else {
        return Ok(None);
    };

    let start = Appointment::local_start(date, time)?;

    Appointment::first_overlapping(user, date, start, duration, slot.appointment).await
}
