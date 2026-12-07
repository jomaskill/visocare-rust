//! How an appointment reads as a Google Calendar event and back, ported from
//! the PHP app's `GoogleEventId`, `GoogleEventPayload` and `GoogleEventTimes`.
//! Both apps write the same ids and payloads, so an event either one exported
//! is recognised by the other.

use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::{Value, json};

use crate::models::Appointment;
use crate::support::legal_time::TIMEZONE;

/// The id VisoCare gives the event it creates for an appointment, so a
/// retried insert finds the event the first attempt left behind.
pub fn event_id(connection_id: i64, appointment_id: i64) -> String {
    format!("visocare{connection_id}v{appointment_id}")
}

/// Whether VisoCare created the event for an appointment of this connection.
pub fn belongs_to_connection(event_id: &str, connection_id: i64) -> bool {
    event_id.starts_with(&format!("visocare{connection_id}v"))
}

/// The event body: who and what, a link back to VisoCare, and when. A timed
/// visit carries Brasília wall-clock times; an untimed one is all-day.
/// Nothing else about the patient ever leaves VisoCare.
pub fn payload(appointment: &Appointment, patient_name: &str, app_url: &str) -> laravel::Result<Value> {
    payload_for(
        appointment.scheduled_on,
        appointment.starts_at,
        appointment.duration_minutes,
        &format!("{patient_name} · {}", appointment.planned_title()),
        app_url,
    )
}

fn payload_for(
    scheduled_on: civil::Date,
    starts_at: Option<Timestamp>,
    duration_minutes: i16,
    summary: &str,
    app_url: &str,
) -> laravel::Result<Value> {
    let (start, end) = match starts_at {
        Some(starts_at) => {
            let start = starts_at.in_tz(TIMEZONE)?;
            let end = start.checked_add(i64::from(duration_minutes).minutes())?;

            (
                json!({ "dateTime": start.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(), "timeZone": TIMEZONE }),
                json!({ "dateTime": end.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(), "timeZone": TIMEZONE }),
            )
        }
        None => (
            json!({ "date": scheduled_on.to_string() }),
            json!({ "date": scheduled_on.tomorrow()?.to_string() }),
        ),
    };

    Ok(json!({
        "summary": summary,
        "description": format!("Abrir no VisoCare: {app_url}"),
        "start": start,
        "end": end,
    }))
}

/// When an event happens, as VisoCare stores a visit: the Brasília day, the
/// start (none for an all-day event) and the length in minutes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventTimes {
    pub scheduled_on: civil::Date,
    pub starts_at: Option<Timestamp>,
    pub duration_minutes: Option<i16>,
}

impl EventTimes {
    /// `None` for an event without a readable start and end. A timed event
    /// lasts between 5 minutes and a day, as the appointment form allows.
    pub fn from_event(event: &Value) -> Option<Self> {
        let start = event.get("start")?.as_object()?;

        if let Some(start) = start.get("dateTime").and_then(Value::as_str) {
            let end = event.get("end")?.get("dateTime")?.as_str()?;

            return Self::timed(start, end);
        }

        let day = start.get("date")?.as_str()?.parse().ok()?;

        Some(Self {
            scheduled_on: day,
            starts_at: None,
            duration_minutes: None,
        })
    }

    fn timed(start: &str, end: &str) -> Option<Self> {
        let starts_at: Timestamp = start.parse().ok()?;
        let ends_at: Timestamp = end.parse().ok()?;

        let minutes = (ends_at.duration_since(starts_at).as_secs_f64() / 60.0).round();
        let duration_minutes = minutes.clamp(5.0, 1440.0) as i16;

        Some(Self {
            scheduled_on: starts_at.in_tz(TIMEZONE).ok()?.date(),
            starts_at: Some(starts_at),
            duration_minutes: Some(duration_minutes),
        })
    }

    /// The same day and start to the second, and, for a timed visit, the
    /// same length.
    pub fn same_as(&self, other: &Self) -> bool {
        if self.scheduled_on != other.scheduled_on {
            return false;
        }

        let (a, b) = (
            self.starts_at.map(Timestamp::as_second),
            other.starts_at.map(Timestamp::as_second),
        );

        a == b && (a.is_none() || self.duration_minutes == other.duration_minutes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP_URL: &str = "https://viso.test/inicio";

    fn day() -> civil::Date {
        civil::date(2026, 9, 21)
    }

    #[test]
    fn event_ids_are_deterministic_per_connection() {
        assert_eq!(event_id(3, 41), "visocare3v41");
        assert!(belongs_to_connection("visocare3v41", 3));
        assert!(!belongs_to_connection("visocare31v41", 3));
        assert!(!belongs_to_connection("abc", 3));
    }

    #[test]
    fn the_payload_has_exactly_the_four_agreed_keys() -> laravel::Result<()> {
        let payload = payload_for(day(), None, 60, "Ana Souza · Avaliação", APP_URL)?;
        let mut keys: Vec<_> = payload
            .as_object()
            .map(|body| body.keys().cloned().collect())
            .unwrap_or_default();
        keys.sort();

        assert_eq!(keys, ["description", "end", "start", "summary"]);
        assert_eq!(payload["summary"], "Ana Souza · Avaliação");
        assert_eq!(payload["description"], "Abrir no VisoCare: https://viso.test/inicio");

        Ok(())
    }

    #[test]
    fn a_timed_appointment_sends_sao_paulo_offsets() -> laravel::Result<()> {
        let starts_at: Timestamp = "2026-09-21T17:00:00Z".parse()?;
        let payload = payload_for(day(), Some(starts_at), 30, "Ana", APP_URL)?;

        assert_eq!(
            payload["start"],
            json!({ "dateTime": "2026-09-21T14:00:00-03:00", "timeZone": "America/Sao_Paulo" })
        );
        assert_eq!(
            payload["end"],
            json!({ "dateTime": "2026-09-21T14:30:00-03:00", "timeZone": "America/Sao_Paulo" })
        );

        Ok(())
    }

    #[test]
    fn an_untimed_appointment_spans_one_day() -> laravel::Result<()> {
        let payload = payload_for(day(), None, 60, "Ana", APP_URL)?;

        assert_eq!(payload["start"], json!({ "date": "2026-09-21" }));
        assert_eq!(payload["end"], json!({ "date": "2026-09-22" }));

        Ok(())
    }

    #[test]
    fn a_timed_event_reads_the_brasilia_day_and_length() -> laravel::Result<()> {
        let times = EventTimes::from_event(&json!({
            "start": { "dateTime": "2026-09-21T14:00:00-03:00" },
            "end": { "dateTime": "2026-09-21T15:00:00-03:00" },
        }));

        assert_eq!(
            times,
            Some(EventTimes {
                scheduled_on: day(),
                starts_at: Some("2026-09-21T17:00:00Z".parse()?),
                duration_minutes: Some(60),
            })
        );

        Ok(())
    }

    #[test]
    fn an_all_day_event_has_no_start_or_length() {
        let times = EventTimes::from_event(&json!({
            "start": { "date": "2026-09-21" },
            "end": { "date": "2026-09-22" },
        }));

        assert_eq!(
            times,
            Some(EventTimes {
                scheduled_on: day(),
                starts_at: None,
                duration_minutes: None,
            })
        );
    }

    #[test]
    fn an_event_after_midnight_utc_lands_on_the_brasilia_day_before() {
        let times = EventTimes::from_event(&json!({
            "start": { "dateTime": "2026-09-22T01:30:00Z" },
            "end": { "dateTime": "2026-09-22T02:00:00Z" },
        }));

        assert_eq!(times.map(|times| times.scheduled_on), Some(day()));
    }

    #[test]
    fn the_length_stays_between_five_minutes_and_a_day() {
        let length = |start: &str, end: &str| {
            EventTimes::from_event(&json!({ "start": { "dateTime": start }, "end": { "dateTime": end } }))
                .and_then(|times| times.duration_minutes)
        };

        assert_eq!(
            length("2026-09-21T14:00:00-03:00", "2026-09-21T14:00:01-03:00"),
            Some(5)
        );
        assert_eq!(
            length("2026-09-21T00:00:00-03:00", "2026-09-23T00:00:00-03:00"),
            Some(1440)
        );
    }

    #[test]
    fn malformed_events_are_unreadable() {
        for event in [
            json!({}),
            json!({ "start": {} }),
            json!({ "start": "not-an-object" }),
            json!({ "start": { "dateTime": "2026-09-21T14:00:00-03:00" } }),
            json!({ "start": { "dateTime": "not-a-date" }, "end": { "dateTime": "2026-09-21T15:00:00-03:00" } }),
            json!({ "start": { "date": "21/09/2026" } }),
        ] {
            assert_eq!(EventTimes::from_event(&event), None, "{event}");
        }
    }

    #[test]
    fn times_match_to_the_second_and_untimed_ones_ignore_the_length() -> laravel::Result<()> {
        let start: Timestamp = "2026-09-21T17:00:00Z".parse()?;
        let timed = |minutes| EventTimes {
            scheduled_on: day(),
            starts_at: Some(start),
            duration_minutes: Some(minutes),
        };
        let untimed = |minutes| EventTimes {
            scheduled_on: day(),
            starts_at: None,
            duration_minutes: minutes,
        };

        assert!(timed(60).same_as(&timed(60)));
        assert!(!timed(60).same_as(&timed(30)));
        assert!(!timed(60).same_as(&untimed(Some(60))));
        assert!(untimed(None).same_as(&untimed(Some(60))));

        Ok(())
    }
}
