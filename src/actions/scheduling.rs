use laravel::db;
use laravel::model::{create, update};

use crate::jobs::google_calendar::ExportAppointmentToGoogle;
use crate::models::{
    Appointment, AppointmentOrigin, AppointmentOutcome, AppointmentVisitType, Patient, Procedure, ReturnRequest, User,
};

/// Ties a newly recorded procedure to the visit it was performed at and marks
/// that visit attended. When there is no such visit, or it can no longer take
/// the procedure, a walk-in visit goes on the agenda for the procedure's day,
/// so every procedure has one.
pub async fn link_procedure(
    procedure: &Procedure,
    patient: &Patient,
    appointment_id: Option<i64>,
    actor: &User,
) -> laravel::Result<Appointment> {
    laravel::abort_unless(
        patient.user_id == Some(actor.id) && procedure.patient_id == patient.id,
        403,
    )?;

    db::transaction(async |_| {
        let booked = match appointment_id {
            Some(id) => link_booked(id, procedure, actor).await?,
            None => None,
        };
        let visit = match booked {
            Some(linked) => linked,
            None => link_walk_in(procedure, actor).await?,
        };

        // Someone who asked to come back and simply showed up is answered too.
        ReturnRequest::answer_with(&visit, procedure.category).await?;

        Ok(visit)
    })
    .await
}

async fn link_booked(id: i64, procedure: &Procedure, actor: &User) -> laravel::Result<Option<Appointment>> {
    let Some(mut appointment) = Appointment::query()
        .filter(Appointment::id.eq(id))
        .lock_for_update()
        .first()
        .await?
    else {
        return Ok(None);
    };

    if appointment.user_id != actor.id
        || appointment.patient_id != procedure.patient_id
        || appointment.procedure_id.is_some()
        || appointment.is_cancelled()
    {
        return Ok(None);
    }

    update!(appointment {
        procedure_id: procedure.id,
        outcome: AppointmentOutcome::Compareceu,
        outcome_at: laravel::now(),
    })
    .await?;

    Ok(Some(appointment))
}

/// The walk-in visit is flagged for the next Google Agenda sync. A procedure
/// holds at most one visit, so losing a race to another request hands back
/// the visit that request made.
async fn link_walk_in(procedure: &Procedure, actor: &User) -> laravel::Result<Appointment> {
    let created = db::transaction(async |_| {
        create!(Appointment {
            user_id: actor.id,
            patient_id: procedure.patient_id,
            scheduled_on: procedure.procedure_date,
            duration_minutes: 60,
            visit_type: AppointmentVisitType::Procedimento,
            category: procedure.category,
            origin: AppointmentOrigin::AutoFromProcedure,
            procedure_id: procedure.id,
            outcome: AppointmentOutcome::Compareceu,
            outcome_at: laravel::now(),
            google_sync_pending_at: laravel::now(),
        })
        .await
    })
    .await;

    match created {
        Err(error) if db::is_unique_violation(&error) => Appointment::query()
            .filter(Appointment::procedure_id.eq(procedure.id))
            .first()
            .await?
            .ok_or(error),
        Ok(walk_in) => {
            ExportAppointmentToGoogle::dispatch_for(&walk_in).await?;

            Ok(walk_in)
        }
        created => created,
    }
}
