use laravel::db;
use laravel::model::{create, update};
use laravel::time::{Timestamp, civil};

use crate::jobs::google_calendar::ExportAppointmentToGoogle;
use crate::models::{
    Appointment, AppointmentOrigin, AppointmentOutcome, AppointmentVisitType, Patient, Procedure, ProcedureCategory,
    User,
};

/// A visit to put on the agenda. Without `starts_at` it only holds the day.
pub struct Booking {
    pub scheduled_on: civil::Date,
    pub starts_at: Option<Timestamp>,
    pub duration_minutes: i16,
    pub visit_type: AppointmentVisitType,
    pub category: Option<ProcedureCategory>,
}

/// Books the visit and sends it to the professional's Google Agenda. A clash
/// with another visit is the caller's to report: it never stops a booking.
pub async fn book(user: &User, patient: &Patient, booking: Booking) -> laravel::Result<Appointment> {
    laravel::abort_unless(patient.is_active_for(user), 404)?;

    let appointment = create!(Appointment {
        user: user,
        patient: patient,
        scheduled_on: booking.scheduled_on,
        starts_at: booking.starts_at,
        duration_minutes: booking.duration_minutes,
        visit_type: booking.visit_type,
        category: booking.category,
        origin: AppointmentOrigin::Scheduled,
        google_sync_pending_at: laravel::now(),
    })
    .await?;
    ExportAppointmentToGoogle::dispatch_for(&appointment).await?;

    Ok(appointment)
}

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
        if let Some(id) = appointment_id
            && let Some(linked) = link_booked(id, procedure, actor).await?
        {
            return Ok(linked);
        }

        link_walk_in(procedure, actor).await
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
