use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{DatabaseRules, Rule, Rules, ValidatesRequest, invalid};

use crate::jobs::google_calendar::ExportAppointmentToGoogle;
use crate::models::{
    Appointment, AppointmentOrigin, AppointmentVisitType, GoogleCalendarConnection, Patient, ProcedureCategory,
    UnlinkedGoogleSlot, User,
};

/// The "Vincular paciente" dialog: the patient the Google event is for and
/// what kind of visit it is. Day, time and length come from the event.
#[laravel::input]
pub struct SlotLink {
    #[validate(invalid = "Selecione um paciente da lista.")]
    pub patient_id: Option<i64>,
    #[validate(
        required.message("Escolha o tipo de visita."),
        invalid = "Escolha um tipo de visita da lista."
    )]
    pub visit_type: AppointmentVisitType,
    #[validate(invalid = "Escolha uma categoria da lista.")]
    pub category: Option<ProcedureCategory>,
}

impl ValidatesRequest for SlotLink {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, mut rules: Rules) -> laravel::Result<Rules> {
        if let Some(user) = request.user::<User>().await? {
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

/// Turns an event added straight in Google Agenda into the patient's
/// appointment. The appointment adopts the event, so the export that
/// follows renames it in place instead of creating a second one. A slot
/// already linked or gone from Google is reported on the dialog; another
/// professional's slot is refused, as PHP's `LinkUnlinkedGoogleSlot` did.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(slot_id): Params<i64>,
    Valid(input): Valid<SlotLink>,
) -> laravel::Result<Redirect> {
    let appointment = db::transaction(async |_| {
        let Some(slot) = UnlinkedGoogleSlot::query()
            .filter(UnlinkedGoogleSlot::id.eq(slot_id))
            .lock_for_update()
            .first()
            .await?
        else {
            invalid!(slot => "Este horário já foi vinculado ou removido do Google Agenda.");
        };

        laravel::abort_unless(slot.user_id == user.id, 403)?;

        let patient = Patient::query()
            .filter(Patient::for_user(&user))
            .filter(Patient::id.eq(input.patient_id.unwrap_or_default()))
            .first_or_fail()
            .await?;
        let calendar_id = GoogleCalendarConnection::find(slot.google_calendar_connection_id)
            .await?
            .and_then(|connection| connection.google_calendar_id);
        let duration_minutes = slot.duration_minutes.unwrap_or(60);
        let now = laravel::now().timestamp();

        let appointment = create!(Appointment {
            user_id: slot.user_id,
            patient: &patient,
            scheduled_on: slot.scheduled_on,
            starts_at: slot.starts_at,
            duration_minutes: duration_minutes,
            visit_type: input.visit_type,
            category: input.category,
            origin: AppointmentOrigin::LinkedFromGoogle,
            google_calendar_id: calendar_id,
            google_event_id: slot.google_event_id.clone(),
            google_etag: slot.google_etag.clone(),
            google_synced_at: now,
            google_synced_scheduled_on: slot.scheduled_on,
            google_synced_starts_at: slot.starts_at,
            google_synced_duration_minutes: duration_minutes,
            google_sync_pending_at: now,
        })
        .await?;

        slot.delete().await?;

        Ok(appointment)
    })
    .await?;

    ExportAppointmentToGoogle::dispatch_for(&appointment).await?;
    inertia::flash("toast", "Paciente vinculado.")?;

    Ok(Redirect::back())
}
