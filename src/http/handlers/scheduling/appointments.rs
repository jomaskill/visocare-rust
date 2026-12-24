use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use laravel::validation::{DatabaseRules, Rule, Rules, ValidatesRequest, invalid};
use serde::Serialize;

use crate::models::{
    Appointment, AppointmentOrigin, AppointmentOutcome, AppointmentVisitType, Patient, ProcedureCategory,
    ReturnRequest, TreatmentPlanAnswer, User,
};

/// The appointment dialog, both when booking a visit and when editing one.
/// The patient is picked only when booking: an edit keeps the visit's own.
#[laravel::input]
pub struct AppointmentDetails {
    #[validate(invalid = "Selecione um paciente da lista.")]
    pub patient_id: Option<i64>,
    #[validate(required.message("Informe a data."), invalid = "Informe uma data válida.")]
    pub scheduled_on: civil::Date,
    #[serde(default)]
    pub without_time: bool,
    pub starts_at: Option<String>,
    #[validate(
        required.message("Informe a duração em minutos."),
        min_value(5).message("A duração deve ser de pelo menos 5 minutos."),
        max_value(720).message("A duração deve ser de no máximo 720 minutos."),
        invalid = "A duração deve ser um número inteiro de minutos.",
    )]
    pub duration_minutes: i16,
    #[validate(
        required.message("Escolha o tipo de visita."),
        invalid = "Escolha um tipo de visita da lista."
    )]
    pub visit_type: AppointmentVisitType,
    #[validate(invalid = "Escolha uma categoria da lista.")]
    pub category: Option<ProcedureCategory>,
    /// The accepted orçamento this visit is booked for, if any.
    pub treatment_plan_id: Option<i64>,
}

impl ValidatesRequest for AppointmentDetails {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    /// An untimed visit ignores whatever time the form still holds, and only
    /// a new booking names its patient, who must be one of the
    /// professional's active patients.
    async fn rules(&self, request: &Request, mut rules: Rules) -> laravel::Result<Rules> {
        if !self.without_time {
            rules = rules.field(
                "starts_at",
                [
                    Rule::required().message("Informe o horário ou marque Sem horário."),
                    Rule::date_format(["%H:%M"])?.message("Informe um horário válido."),
                ],
            );
        }

        if request.route("appointment").is_none()
            && let Some(user) = request.user::<User>().await?
        {
            rules = rules.field(
                "patient_id",
                (
                    Rule::required().message("Selecione um paciente."),
                    Rule::exists(Patient::id)
                        .filter(Patient::for_user(&user))
                        .message("Selecione um paciente da lista."),
                ),
            );
        }

        Ok(rules)
    }
}

impl AppointmentDetails {
    fn starts_at(&self) -> laravel::Result<Option<Timestamp>> {
        match self.starts_at.as_deref().filter(|_| !self.without_time) {
            Some(time) => Ok(Some(Appointment::local_start(
                self.scheduled_on,
                civil::Time::strptime("%H:%M", time)?,
            )?)),
            None => Ok(None),
        }
    }
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<AppointmentDetails>,
) -> laravel::Result<Redirect> {
    let patient = Patient::find_or_fail(input.patient_id.unwrap_or_default()).await?;
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    let starts_at = input.starts_at()?;
    let clash = overlapping(&user, &input, starts_at, None).await?;

    let appointment = create!(Appointment {
        user: &user,
        patient: &patient,
        scheduled_on: input.scheduled_on,
        starts_at: starts_at,
        duration_minutes: input.duration_minutes,
        visit_type: input.visit_type,
        category: input.category,
        origin: AppointmentOrigin::Scheduled,
        google_sync_pending_at: laravel::now(),
    })
    .await?;

    if let Some(category) = input.category {
        ReturnRequest::answer_with(&appointment, category).await?;
    }

    if let Some(plan_id) = input.treatment_plan_id {
        TreatmentPlanAnswer::book(plan_id, &appointment, &user).await?;
    }

    crate::jobs::google_calendar::ExportAppointmentToGoogle::dispatch_for(&appointment).await?;

    saved(clash)
}

/// The visit as the dialog opens it for editing, in the shape of the
/// form's `EditableAppointment`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditableAppointment {
    id: i64,
    patient_name: String,
    scheduled_on: civil::Date,
    starts_at: Option<String>,
    duration_minutes: i16,
    visit_type: AppointmentVisitType,
    category: Option<ProcedureCategory>,
}

/// A tap on a visit in the agenda fills the dialog from what is saved now,
/// as the Livewire `edit-appointment` listener reloaded it. Another
/// professional's visit is as missing as a deleted one.
pub async fn edit(
    Authenticated(user): Authenticated<User>,
    mut appointment: Appointment,
) -> laravel::Result<Json<EditableAppointment>> {
    laravel::abort_unless(appointment.user_id == user.id, 404)?;

    appointment.load(Appointment::patient).await?;

    Ok(Json(EditableAppointment {
        id: appointment.id,
        patient_name: appointment.patient.name.clone(),
        scheduled_on: appointment.scheduled_on,
        starts_at: appointment.local_time()?,
        duration_minutes: appointment.duration_minutes,
        visit_type: appointment.visit_type,
        category: appointment.category,
    }))
}

/// Moving the visit to another day or time remembers where it was, as the
/// agenda shows rescheduled visits. A visit already closed as a no-show or
/// cancellation stays as it was: the professional books a new one instead.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut appointment: Appointment,
    Valid(input): Valid<AppointmentDetails>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(appointment.user_id == user.id, 404)?;

    if matches!(
        appointment.outcome,
        Some(AppointmentOutcome::Faltou | AppointmentOutcome::Cancelado)
    ) {
        invalid!(appointment => "Este atendimento já foi encerrado. Crie um novo agendamento.");
    }

    let starts_at = input.starts_at()?;
    let clash = overlapping(&user, &input, starts_at, Some(appointment.id)).await?;

    let moved = appointment.scheduled_on != input.scheduled_on || appointment.starts_at != starts_at;
    let (previous_scheduled_on, previous_starts_at, rescheduled_at) = if moved {
        (
            Some(appointment.scheduled_on),
            appointment.starts_at,
            Some(laravel::now().timestamp()),
        )
    } else {
        (
            appointment.previous_scheduled_on,
            appointment.previous_starts_at,
            appointment.rescheduled_at,
        )
    };

    update!(appointment {
        scheduled_on: input.scheduled_on,
        starts_at: starts_at,
        duration_minutes: input.duration_minutes,
        visit_type: input.visit_type,
        category: input.category,
        previous_scheduled_on: previous_scheduled_on,
        previous_starts_at: previous_starts_at,
        rescheduled_at: rescheduled_at,
        google_sync_pending_at: Some(laravel::now()),
        google_time_changed_at: None::<Timestamp>,
        google_needs_review_at: None::<Timestamp>,
    })
    .await?;
    crate::jobs::google_calendar::ExportAppointmentToGoogle::dispatch_for(&appointment).await?;

    saved(clash)
}

async fn overlapping(
    user: &User,
    input: &AppointmentDetails,
    starts_at: Option<Timestamp>,
    ignoring: Option<i64>,
) -> laravel::Result<Option<Appointment>> {
    let Some(start) = starts_at else {
        return Ok(None);
    };

    Appointment::first_overlapping(
        user,
        input.scheduled_on,
        start,
        i64::from(input.duration_minutes),
        ignoring,
    )
    .await
}

/// A clash never blocks the booking; the toast tells the professional which
/// visit already holds the slot.
fn saved(clash: Option<Appointment>) -> laravel::Result<Redirect> {
    let message = match clash {
        Some(existing) => format!(
            "Agendamento salvo. Este horário já tem outro agendamento ({}, {}).",
            existing.patient.name,
            existing.local_time()?.unwrap_or_default(),
        ),
        None => "Agendamento salvo.".to_owned(),
    };

    inertia::flash("toast", message)?;

    Ok(Redirect::back())
}
