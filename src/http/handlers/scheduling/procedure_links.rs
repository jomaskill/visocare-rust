use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::patients::procedures::{self, ReturnPreview};
use crate::models::{Appointment, Patient, User};

/// "Registrar procedimento" on an agenda card: the procedure wizard, set to
/// the visit's day and category. A visit that already has its procedure
/// opens that procedure instead.
pub async fn create(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    appointment: Appointment,
    Query(preview): Query<ReturnPreview>,
) -> laravel::Result<Response> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;
    laravel::abort_unless(
        appointment.user_id == user.id && appointment.patient_id == patient.id && !appointment.is_cancelled(),
        403,
    )?;

    if let Some(procedure) = appointment.procedure_id {
        return Ok(Redirect::to(format!("/patients/{}/procedures/{procedure}/edit", patient.id)).into_response());
    }

    Ok(procedures::form(user, patient, preview, Some(&appointment))?.into_response())
}
