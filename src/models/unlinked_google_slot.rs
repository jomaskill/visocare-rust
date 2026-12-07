use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, civil};

use crate::models::{GoogleCalendarConnection, User};
use crate::support::legal_time::TIMEZONE;

/// An event the professional added straight to the VisoCare calendar in
/// Google Agenda, which no appointment owns yet. It shows on the agenda
/// until the professional links a patient to it.
#[model]
pub struct UnlinkedGoogleSlot {
    pub id: i64,
    pub user_id: i64,
    pub google_calendar_connection_id: i64,
    pub google_event_id: String,
    pub google_etag: Option<String>,
    pub recurring_event_id: Option<String>,
    pub summary: Option<String>,
    pub scheduled_on: civil::Date,
    pub starts_at: Option<Timestamp>,
    pub duration_minutes: Option<i16>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to(foreign_key = "google_calendar_connection_id")]
    pub connection: BelongsTo<GoogleCalendarConnection>,
}

impl UnlinkedGoogleSlot {
    pub fn for_user(user: &User) -> Condition {
        UnlinkedGoogleSlot::user_id.eq(user.id)
    }

    /// The event's title, or "Sem título" for an event Google holds without one.
    pub fn display_title(&self) -> String {
        match self.summary.as_deref().map(str::trim) {
            Some(summary) if !summary.is_empty() => summary.to_owned(),
            _ => "Sem título".to_owned(),
        }
    }
}

#[factory(UnlinkedGoogleSlot)]
pub struct UnlinkedGoogleSlotFactory;

impl UnlinkedGoogleSlotFactory {
    /// Today at 15:00 in Brasília. Pass `.recycle(&user)` so the slot and its
    /// connection share a professional.
    fn definition(fake: &mut Faker) -> impl IntoCreate<UnlinkedGoogleSlot> {
        let today = laravel::now().in_tz(TIMEZONE).expect("known time zone").date();
        let starts_at = today
            .at(15, 0, 0, 0)
            .in_tz(TIMEZONE)
            .expect("valid Brasília time")
            .timestamp();

        create!(UnlinkedGoogleSlot {
            user: User::factory(),
            connection: GoogleCalendarConnection::factory(),
            google_event_id: format!("google-event-{}", fake.number(1..=999_999)),
            google_etag: "\"slot-etag\"",
            summary: "Consulta externa",
            scheduled_on: today,
            starts_at: starts_at,
            duration_minutes: 60,
        })
    }
}
