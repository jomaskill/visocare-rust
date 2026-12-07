use app::actions::google_calendar_import;
use app::jobs::google_calendar::{ExportAppointmentToGoogle, ReconcileGoogleCalendar};
use app::models::{
    Appointment, AppointmentOutcome, AppointmentRemoval, GoogleCalendarConnection, GoogleCalendarConnectionStatus,
    Patient, UnlinkedGoogleSlot, User,
};
use laravel::crypt;
use laravel::http::Method;
use laravel::http::client::{self, HttpFake};
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::Value;

const CALENDAR: &str = "cal-r@group.calendar.google.com";
const LIST: &str = "calendar/v3/calendars/*/events*";
const DESCRIPTION: &str = "Abrir no VisoCare: http://localhost/inicio";

fn configured() -> Application {
    app::testing::configure()
        .with_env("GOOGLE_CLIENT_ID", "test-client-id.apps.googleusercontent.com")
        .with_env("GOOGLE_CLIENT_SECRET", "test-client-secret")
        .create()
}

/// Friday 18 September 2026, 10:00 in São Paulo.
fn friday(app: &Application) -> laravel::Result<()> {
    app.travel_to(civil::date(2026, 9, 18).at(10, 0, 0, 0).in_tz("America/Sao_Paulo")?);

    Ok(())
}

fn at(day: &str, time: &str) -> Timestamp {
    format!("{day}T{time}:00-03:00").parse().expect("a valid moment")
}

async fn connected_professional() -> laravel::Result<(User, GoogleCalendarConnection, Patient)> {
    let user = User::factory().create().await?;
    let connection = create!(GoogleCalendarConnection::factory() {
        user_id: user.id,
        google_calendar_id: CALENDAR,
    })
    .await?;
    let patient = create!(Patient::factory() { user: &user, name: "Heloísa Brandão" }).await?;

    Ok((user, connection, patient))
}

/// A visit VisoCare exported at `synced` and that now sits at `local`.
async fn linked(
    patient: &Patient,
    connection: &GoogleCalendarConnection,
    local: (&str, Option<&str>),
    synced: (&str, Option<&str>),
) -> laravel::Result<Appointment> {
    let day: civil::Date = local.0.parse()?;
    let time = local.1.map(|time| civil::Time::strptime("%H:%M", time)).transpose()?;
    let synced_day: civil::Date = synced.0.parse()?;

    let mut appointment = create!(Appointment::factory().on(day, time) {
        user_id: connection.user_id,
        patient: patient,
        google_calendar_id: CALENDAR,
        google_etag: "\"e0\"",
        google_synced_scheduled_on: synced_day,
        google_synced_starts_at: synced.1.map(|time| at(synced.0, time)),
        google_synced_duration_minutes: 60_i16,
    })
    .await?;
    let event_id = format!("visocare{}v{}", connection.id, appointment.id);
    update!(appointment {
        google_event_id: Some(event_id)
    })
    .await?;

    Ok(appointment)
}

fn timed_event(id: &str, summary: &str, start: &str, end: &str) -> Value {
    json!({
        "id": id,
        "status": "confirmed",
        "summary": summary,
        "description": DESCRIPTION,
        "start": { "dateTime": start },
        "end": { "dateTime": end },
        "etag": "\"e1\"",
    })
}

fn page(items: Value, sync_token: Option<&str>) -> Value {
    json!({ "items": items, "nextSyncToken": sync_token })
}

fn google_lists(body: Value) -> HttpFake {
    client::fake().with(LIST, body).prevent_stray_requests()
}

async fn reconcile(connection: &GoogleCalendarConnection) -> laravel::Result<google_calendar_import::Report> {
    let mut connection = GoogleCalendarConnection::find_or_fail(connection.id).await?;

    google_calendar_import::reconcile(&mut connection).await
}

async fn stored_sync_token(connection: &GoogleCalendarConnection) -> laravel::Result<Option<String>> {
    GoogleCalendarConnection::find_or_fail(connection.id)
        .await?
        .decrypted_sync_token()
}

async fn with_sync_token(connection: &GoogleCalendarConnection, token: &str) -> laravel::Result<()> {
    let mut connection = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    update!(connection {
        sync_token: Some(crypt::encrypt_string(token)?)
    })
    .await
}

fn query_of(url: &str) -> Vec<(String, String)> {
    url.split_once('?')
        .map(|(_, query)| {
            query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .map(|(key, value)| (key.to_owned(), value.to_owned()))
                .collect()
        })
        .unwrap_or_default()
}

fn has_param(url: &str, key: &str, value: Option<&str>) -> bool {
    query_of(url)
        .iter()
        .any(|(k, v)| k == key && value.is_none_or(|value| v == value))
}

async fn slots_of(connection: &GoogleCalendarConnection) -> laravel::Result<Vec<UnlinkedGoogleSlot>> {
    UnlinkedGoogleSlot::query()
        .filter(UnlinkedGoogleSlot::google_calendar_connection_id.eq(connection.id))
        .get()
        .await
}

#[laravel::test]
async fn a_visit_moved_in_google_moves_in_visocare_and_keeps_its_history(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let appointment = linked(
        &patient,
        &connection,
        ("2026-09-21", Some("14:00")),
        ("2026-09-21", Some("14:00")),
    )
    .await?;
    let event_id = appointment.google_event_id.clone().unwrap_or_default();
    let http = google_lists(page(
        json!([timed_event(
            &event_id,
            "Heloísa Brandão · Procedimento",
            "2026-09-21T16:00:00-03:00",
            "2026-09-21T17:00:00-03:00"
        )]),
        Some("tok-1"),
    ));

    app.job(ReconcileGoogleCalendar {
        connection_id: connection.id,
    })
    .await
    .assert_succeeded();

    http.assert_sent(|request| {
        has_param(request.url(), "singleEvents", Some("true"))
            && has_param(request.url(), "showDeleted", Some("true"))
            && !has_param(request.url(), "syncToken", None)
    });

    let appointment = Appointment::find_or_fail(appointment.id).await?;
    assert_eq!(appointment.starts_at, Some(at("2026-09-21", "16:00")));
    assert_eq!(appointment.previous_starts_at, Some(at("2026-09-21", "14:00")));
    assert_eq!(appointment.previous_scheduled_on, Some(civil::date(2026, 9, 21)));
    assert!(appointment.rescheduled_at.is_some());
    assert!(appointment.google_time_changed_at.is_some());
    assert_eq!(appointment.google_synced_starts_at, appointment.starts_at);
    assert_eq!(appointment.google_etag.as_deref(), Some("\"e1\""));
    assert!(appointment.google_sync_pending_at.is_none());

    let stored = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    assert_eq!(stored.decrypted_sync_token()?.as_deref(), Some("tok-1"));
    assert_ne!(stored.sync_token.as_deref(), Some("tok-1"));
    assert!(stored.last_synced_at.is_some());

    app.travel_to(civil::date(2026, 9, 21).at(9, 0, 0, 0).in_tz("America/Sao_Paulo")?);
    let user = User::find_or_fail(connection.user_id).await?;
    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("agenda.timed.0.appointment.time", "16:00")
        .equals("agenda.timed.0.appointment.timeChangedInGoogle", true);

    Ok(())
}

#[laravel::test]
async fn the_listing_carries_the_stored_sync_token_and_nothing_else(_app: Application) -> laravel::Result<()> {
    let (_, connection, _) = connected_professional().await?;
    with_sync_token(&connection, "tok-stored").await?;
    let http = google_lists(page(json!([]), Some("tok-next")));

    reconcile(&connection).await?;

    http.assert_sent(|request| {
        request.method() == Method::GET
            && has_param(request.url(), "syncToken", Some("tok-stored"))
            && has_param(request.url(), "singleEvents", Some("true"))
            && has_param(request.url(), "showDeleted", Some("true"))
            && ["timeMin", "timeMax", "orderBy", "q", "updatedMin"]
                .iter()
                .all(|key| !has_param(request.url(), key, None))
    });
    assert_eq!(stored_sync_token(&connection).await?.as_deref(), Some("tok-next"));

    Ok(())
}

#[laravel::test]
async fn both_pages_are_applied_and_the_last_sync_token_is_kept(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let first = linked(
        &patient,
        &connection,
        ("2026-09-21", Some("14:00")),
        ("2026-09-21", Some("14:00")),
    )
    .await?;
    let second = linked(
        &patient,
        &connection,
        ("2026-09-22", Some("10:00")),
        ("2026-09-22", Some("10:00")),
    )
    .await?;
    let summary = "Heloísa Brandão · Procedimento";
    let _http = client::fake()
        .with(
            LIST,
            client::sequence()
                .push(json!({
                    "items": [timed_event(first.google_event_id.as_deref().unwrap_or_default(), summary, "2026-09-21T15:00:00-03:00", "2026-09-21T16:00:00-03:00")],
                    "nextPageToken": "p2",
                }))
                .push(page(
                    json!([timed_event(second.google_event_id.as_deref().unwrap_or_default(), summary, "2026-09-22T11:00:00-03:00", "2026-09-22T12:00:00-03:00")]),
                    Some("tok-2"),
                )),
        )
        .prevent_stray_requests();

    let report = reconcile(&connection).await?;

    assert_eq!(report.pages, 2);
    assert_eq!(report.applied, 2);
    assert_eq!(
        Appointment::find_or_fail(first.id).await?.starts_at,
        Some(at("2026-09-21", "15:00"))
    );
    assert_eq!(
        Appointment::find_or_fail(second.id).await?.starts_at,
        Some(at("2026-09-22", "11:00"))
    );
    assert_eq!(stored_sync_token(&connection).await?.as_deref(), Some("tok-2"));

    Ok(())
}

#[laravel::test]
async fn an_expired_sync_token_starts_one_full_resync(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    with_sync_token(&connection, "stale-token").await?;
    let appointment = linked(
        &patient,
        &connection,
        ("2026-09-21", Some("14:00")),
        ("2026-09-21", Some("14:00")),
    )
    .await?;
    let http = client::fake()
        .with(
            LIST,
            client::sequence()
                .push(
                    client::response()
                        .status(410)
                        .json(json!({ "error": { "errors": [{ "reason": "fullSyncRequired" }] } })),
                )
                .push(page(
                    json!([timed_event(
                        appointment.google_event_id.as_deref().unwrap_or_default(),
                        "Heloísa Brandão · Procedimento",
                        "2026-09-21T14:00:00-03:00",
                        "2026-09-21T15:00:00-03:00"
                    )]),
                    Some("tok-fresh"),
                )),
        )
        .prevent_stray_requests();

    let report = reconcile(&connection).await?;

    assert!(report.full_resync);
    assert!(report.completed);
    assert_eq!(Appointment::query().count().await?, 1);
    assert!(
        Appointment::find_or_fail(appointment.id)
            .await?
            .google_needs_review_at
            .is_none()
    );
    assert_eq!(stored_sync_token(&connection).await?.as_deref(), Some("tok-fresh"));
    http.assert_sent_count(2);
    http.assert_sent(|request| !has_param(request.url(), "syncToken", None));

    Ok(())
}

#[laravel::test]
async fn both_sides_moving_apart_flags_the_visit_and_reasserts_visocare(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let appointment = linked(
        &patient,
        &connection,
        ("2026-09-21", Some("15:00")),
        ("2026-09-21", Some("14:00")),
    )
    .await?;
    let event_id = appointment.google_event_id.clone().unwrap_or_default();
    let http = client::fake()
        .with(
            "calendar/v3/calendars/*/events/*",
            json!({ "id": event_id, "etag": "\"e-both\"" }),
        )
        .with(
            LIST,
            page(
                json!([timed_event(
                    &event_id,
                    "Heloísa Brandão · Procedimento",
                    "2026-09-21T16:00:00-03:00",
                    "2026-09-21T17:00:00-03:00"
                )]),
                Some("tok-both"),
            ),
        )
        .prevent_stray_requests();

    let report = reconcile(&connection).await?;

    assert_eq!(report.flagged_for_review, 1);
    assert_eq!(report.reexport_queued, 1);
    http.assert_sent(|request| {
        request.method() == Method::PATCH && request.data()["start"]["dateTime"] == "2026-09-21T15:00:00-03:00"
    });

    let appointment = Appointment::find_or_fail(appointment.id).await?;
    assert_eq!(appointment.starts_at, Some(at("2026-09-21", "15:00")));
    assert!(appointment.google_needs_review_at.is_some());
    assert!(appointment.google_sync_pending_at.is_none());

    Ok(())
}

#[laravel::test]
async fn both_sides_moving_together_only_updates_the_snapshot(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let appointment = linked(
        &patient,
        &connection,
        ("2026-09-21", Some("16:00")),
        ("2026-09-21", Some("14:00")),
    )
    .await?;
    let _http = google_lists(page(
        json!([timed_event(
            appointment.google_event_id.as_deref().unwrap_or_default(),
            "Heloísa Brandão · Procedimento",
            "2026-09-21T16:00:00-03:00",
            "2026-09-21T17:00:00-03:00"
        )]),
        None,
    ));

    reconcile(&connection).await?;

    let appointment = Appointment::find_or_fail(appointment.id).await?;
    assert_eq!(appointment.starts_at, Some(at("2026-09-21", "16:00")));
    assert!(appointment.google_needs_review_at.is_none());
    assert!(appointment.google_time_changed_at.is_none());
    assert_eq!(appointment.google_synced_starts_at, Some(at("2026-09-21", "16:00")));

    Ok(())
}

#[laravel::test]
async fn a_title_or_description_edited_in_google_is_overwritten(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let renamed = linked(
        &patient,
        &connection,
        ("2026-09-21", Some("14:00")),
        ("2026-09-21", Some("14:00")),
    )
    .await?;
    let redescribed = linked(
        &patient,
        &connection,
        ("2026-09-22", Some("14:00")),
        ("2026-09-22", Some("14:00")),
    )
    .await?;
    let mut redescribed_event = timed_event(
        redescribed.google_event_id.as_deref().unwrap_or_default(),
        "Heloísa Brandão · Procedimento",
        "2026-09-22T14:00:00-03:00",
        "2026-09-22T15:00:00-03:00",
    );
    redescribed_event["description"] = json!("Notas pessoais");
    let queue = queue::fake();
    let _http = google_lists(page(
        json!([
            timed_event(
                renamed.google_event_id.as_deref().unwrap_or_default(),
                "Renomeado no Google",
                "2026-09-21T14:00:00-03:00",
                "2026-09-21T15:00:00-03:00"
            ),
            redescribed_event,
        ]),
        Some("tok"),
    ));

    let report = reconcile(&connection).await?;

    assert_eq!(report.reexport_queued, 2);
    queue.assert_pushed_times::<ExportAppointmentToGoogle>(2);
    assert!(
        Appointment::find_or_fail(renamed.id)
            .await?
            .google_sync_pending_at
            .is_some()
    );
    assert!(
        Appointment::find_or_fail(redescribed.id)
            .await?
            .google_time_changed_at
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn an_all_day_event_moved_to_another_day_moves_the_untimed_visit(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let appointment = linked(&patient, &connection, ("2026-09-21", None), ("2026-09-21", None)).await?;
    let _http = google_lists(page(
        json!([{
            "id": appointment.google_event_id,
            "status": "confirmed",
            "summary": "Heloísa Brandão · Procedimento",
            "description": DESCRIPTION,
            "start": { "date": "2026-09-23" },
            "end": { "date": "2026-09-24" },
        }]),
        Some("tok"),
    ));

    reconcile(&connection).await?;

    let appointment = Appointment::find_or_fail(appointment.id).await?;
    assert_eq!(appointment.scheduled_on, civil::date(2026, 9, 23));
    assert!(appointment.starts_at.is_none());
    assert_eq!(appointment.duration_minutes, 60);
    assert_eq!(appointment.previous_scheduled_on, Some(civil::date(2026, 9, 21)));

    Ok(())
}

#[laravel::test]
async fn another_professionals_visit_with_the_same_event_id_is_untouched(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let mine = linked(
        &patient,
        &connection,
        ("2026-09-21", Some("14:00")),
        ("2026-09-21", Some("14:00")),
    )
    .await?;
    let other = User::factory().create().await?;
    let other_patient = create!(Patient::factory() { user: &other }).await?;
    let theirs = create!(Appointment::factory().on(civil::date(2026, 9, 21), Some(civil::time(14, 0, 0, 0))) {
        user_id: other.id,
        patient: &other_patient,
        google_calendar_id: "other@group.calendar.google.com",
        google_event_id: mine.google_event_id.clone(),
    })
    .await?;
    let _http = google_lists(page(
        json!([timed_event(
            mine.google_event_id.as_deref().unwrap_or_default(),
            "Heloísa Brandão · Procedimento",
            "2026-09-21T18:00:00-03:00",
            "2026-09-21T19:00:00-03:00"
        )]),
        Some("tok"),
    ));

    reconcile(&connection).await?;

    assert_eq!(
        Appointment::find_or_fail(mine.id).await?.starts_at,
        Some(at("2026-09-21", "18:00"))
    );
    assert_eq!(
        Appointment::find_or_fail(theirs.id).await?.starts_at,
        Some(at("2026-09-21", "14:00"))
    );

    Ok(())
}

#[laravel::test]
async fn a_locally_cancelled_visit_with_an_unchanged_event_stays_as_it_is(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let mut appointment = linked(
        &patient,
        &connection,
        ("2026-09-21", Some("14:00")),
        ("2026-09-21", Some("14:00")),
    )
    .await?;
    update!(appointment {
        outcome: AppointmentOutcome::Cancelado,
        outcome_at: laravel::now(),
    })
    .await?;
    let before = Appointment::find_or_fail(appointment.id).await?;
    let _http = google_lists(page(
        json!([timed_event(
            appointment.google_event_id.as_deref().unwrap_or_default(),
            "Outro título",
            "2026-09-21T16:00:00-03:00",
            "2026-09-21T17:00:00-03:00"
        )]),
        Some("tok"),
    ));

    reconcile(&connection).await?;

    let after = Appointment::find_or_fail(appointment.id).await?;
    assert_eq!(after.starts_at, before.starts_at);
    assert_eq!(after.updated_at, before.updated_at);
    assert!(after.google_sync_pending_at.is_none());

    Ok(())
}

#[laravel::test]
async fn a_runaway_listing_stops_at_a_hundred_pages_and_keeps_the_old_token(_app: Application) -> laravel::Result<()> {
    let (_, connection, _) = connected_professional().await?;
    with_sync_token(&connection, "tok-start").await?;
    let _http = client::fake()
        .with(LIST, json!({ "items": [], "nextPageToken": "always-more" }))
        .prevent_stray_requests();

    let report = reconcile(&connection).await?;

    assert!(!report.completed);
    assert_eq!(stored_sync_token(&connection).await?.as_deref(), Some("tok-start"));

    Ok(())
}

#[laravel::test]
async fn an_event_visocare_deleted_for_a_cancellation_only_loses_its_link(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let mut appointment = linked(
        &patient,
        &connection,
        ("2026-09-21", Some("14:00")),
        ("2026-09-21", Some("14:00")),
    )
    .await?;
    update!(appointment {
        outcome: AppointmentOutcome::Cancelado,
        outcome_at: laravel::now(),
    })
    .await?;
    let _http = google_lists(page(
        json!([{ "id": appointment.google_event_id, "status": "cancelled" }]),
        Some("tok"),
    ));

    reconcile(&connection).await?;

    let appointment = Appointment::find_or_fail(appointment.id).await?;
    assert!(appointment.google_event_id.is_none());
    assert!(appointment.google_calendar_id.is_none());
    assert!(appointment.google_synced_scheduled_on.is_none());
    assert_eq!(AppointmentRemoval::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_visit_deleted_in_google_leaves_the_agenda_with_a_snapshot(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let appointment = linked(
        &patient,
        &connection,
        ("2026-09-21", Some("14:00")),
        ("2026-09-21", Some("14:00")),
    )
    .await?;
    let _http = google_lists(page(
        json!([{ "id": appointment.google_event_id, "status": "cancelled" }]),
        Some("tok"),
    ));

    let report = reconcile(&connection).await?;

    assert_eq!(report.deleted_appointments, 1);
    assert!(Appointment::find(appointment.id).await?.is_none());
    let removal = AppointmentRemoval::query().first().await?.expect("a removal");
    assert_eq!(removal.appointment_id, appointment.id);
    assert_eq!(removal.google_event_id, appointment.google_event_id);
    assert!(slots_of(&connection).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn an_archived_patients_event_is_neither_applied_nor_turned_into_a_slot(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, mut patient) = connected_professional().await?;
    let appointment = linked(
        &patient,
        &connection,
        ("2026-09-21", Some("14:00")),
        ("2026-09-21", Some("14:00")),
    )
    .await?;
    update!(patient {
        deleted_at: laravel::now()
    })
    .await?;
    let _http = google_lists(page(
        json!([timed_event(
            appointment.google_event_id.as_deref().unwrap_or_default(),
            "Editado no Google",
            "2026-09-21T16:00:00-03:00",
            "2026-09-21T17:00:00-03:00"
        )]),
        Some("tok-archived"),
    ));

    let report = reconcile(&connection).await?;

    assert!(report.completed);
    assert_eq!(report.pages, 1);
    assert_eq!(stored_sync_token(&connection).await?.as_deref(), Some("tok-archived"));
    assert!(slots_of(&connection).await?.is_empty());
    assert_eq!(
        Appointment::find_or_fail(appointment.id).await?.starts_at,
        Some(at("2026-09-21", "14:00"))
    );

    Ok(())
}

#[laravel::test]
async fn a_calendar_google_no_longer_has_pauses_syncing(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    with_sync_token(&connection, "tok").await?;
    let mut connection = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    update!(connection {
        channel_id: Some("channel".to_owned()),
        channel_resource_id: Some("resource".to_owned()),
        channel_token: Some(crypt::encrypt_string("secret")?),
        channel_expires_at: Some(laravel::now().plus(2.days()).timestamp()),
    })
    .await?;
    let appointment = linked(
        &patient,
        &connection,
        ("2026-09-21", Some("14:00")),
        ("2026-09-21", Some("14:00")),
    )
    .await?;
    let _http = client::fake().with(LIST, 404).prevent_stray_requests();

    let report = reconcile(&connection).await?;

    assert!(!report.completed);
    let connection = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    assert_eq!(connection.status, GoogleCalendarConnectionStatus::CalendarDeleted);
    assert!(connection.sync_token.is_none());
    assert!(connection.channel_id.is_none());
    assert!(connection.channel_token.is_none());
    assert!(Appointment::find(appointment.id).await?.is_some());
    assert_eq!(AppointmentRemoval::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_revoked_grant_pauses_syncing_and_the_reconciliation_finishes(app: Application) -> laravel::Result<()> {
    let (_, connection, _) = connected_professional().await?;
    let mut connection = connection;
    update!(connection {
        access_token_expires_at: laravel::now().minus(1.hours()).timestamp(),
    })
    .await?;
    let http = client::fake()
        .with(
            "www.googleapis.com/oauth2/v4/token",
            client::response().status(400).json(json!({ "error": "invalid_grant" })),
        )
        .prevent_stray_requests();

    app.job(ReconcileGoogleCalendar {
        connection_id: connection.id,
    })
    .await
    .assert_succeeded();

    http.assert_not_sent(|request| request.url().contains("calendar/v3"));
    assert_eq!(
        GoogleCalendarConnection::find_or_fail(connection.id).await?.status,
        GoogleCalendarConnectionStatus::Paused
    );

    Ok(())
}

#[laravel::test]
async fn a_paused_connection_is_not_reconciled(_app: Application) -> laravel::Result<()> {
    let (_, connection, _) = connected_professional().await?;
    let mut connection = connection;
    update!(connection {
        status: GoogleCalendarConnectionStatus::Paused
    })
    .await?;
    let http = client::fake().prevent_stray_requests();

    let report = reconcile(&connection).await?;

    assert!(report.completed);
    assert_eq!(report.pages, 0);
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn an_event_added_in_google_becomes_a_slot(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, _) = connected_professional().await?;
    let _http = google_lists(page(
        json!([{
            "id": "google-made-1",
            "status": "confirmed",
            "summary": "Consulta marcada no celular",
            "start": { "dateTime": "2026-09-22T09:30:00-03:00" },
            "end": { "dateTime": "2026-09-22T10:15:00-03:00" },
            "etag": "\"g1\"",
        }]),
        Some("tok"),
    ));

    reconcile(&connection).await?;

    let slots = slots_of(&connection).await?;
    assert_eq!(slots.len(), 1);
    assert_eq!(slots[0].user_id, connection.user_id);
    assert_eq!(slots[0].google_event_id, "google-made-1");
    assert_eq!(slots[0].google_etag.as_deref(), Some("\"g1\""));
    assert_eq!(slots[0].summary.as_deref(), Some("Consulta marcada no celular"));
    assert_eq!(slots[0].scheduled_on, civil::date(2026, 9, 22));
    assert_eq!(slots[0].starts_at, Some(at("2026-09-22", "09:30")));
    assert_eq!(slots[0].duration_minutes, Some(45));
    assert_eq!(Appointment::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn each_instance_of_a_recurring_event_is_its_own_slot(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, _) = connected_professional().await?;
    let instance = |week: u8| {
        let day = 21 + 7 * week;
        let (month, day) = if day > 30 { (10, day - 30) } else { (9, day) };

        json!({
            "id": format!("weekly_2026{month:02}{day:02}"),
            "recurringEventId": "weekly",
            "status": "confirmed",
            "summary": "Pilates",
            "start": { "dateTime": format!("2026-{month:02}-{day:02}T08:00:00-03:00") },
            "end": { "dateTime": format!("2026-{month:02}-{day:02}T09:00:00-03:00") },
        })
    };
    let _http = google_lists(page(json!([instance(0), instance(1), instance(2)]), Some("tok")));

    reconcile(&connection).await?;

    let slots = slots_of(&connection).await?;
    assert_eq!(slots.len(), 3);
    assert!(
        slots
            .iter()
            .all(|slot| slot.recurring_event_id.as_deref() == Some("weekly"))
    );

    Ok(())
}

#[laravel::test]
async fn an_all_day_event_becomes_a_slot_without_a_time(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, _) = connected_professional().await?;
    let _http = google_lists(page(
        json!([{ "id": "all-day", "status": "confirmed", "start": { "date": "2026-09-23" }, "end": { "date": "2026-09-24" } }]),
        Some("tok"),
    ));

    reconcile(&connection).await?;

    let slots = slots_of(&connection).await?;
    assert_eq!(slots.len(), 1);
    assert_eq!(slots[0].scheduled_on, civil::date(2026, 9, 23));
    assert!(slots[0].starts_at.is_none());
    assert!(slots[0].duration_minutes.is_none());
    assert!(slots[0].summary.is_none());
    assert_eq!(slots[0].display_title(), "Sem título");

    Ok(())
}

#[laravel::test]
async fn only_events_from_today_to_a_year_ahead_become_slots(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, _) = connected_professional().await?;
    let on = |id: &str, day: &str| json!({ "id": id, "status": "confirmed", "start": { "date": day }, "end": { "date": day } });
    let _http = google_lists(page(
        json!([
            on("yesterday", "2026-09-17"),
            on("today", "2026-09-18"),
            on("last-day", "2027-09-18"),
            on("too-far", "2027-09-19"),
        ]),
        Some("tok"),
    ));

    reconcile(&connection).await?;

    let mut ids: Vec<_> = slots_of(&connection)
        .await?
        .into_iter()
        .map(|slot| slot.google_event_id)
        .collect();
    ids.sort();
    assert_eq!(ids, ["last-day", "today"]);

    Ok(())
}

#[laravel::test]
async fn a_slot_follows_its_event_and_goes_when_the_event_does(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, connection, _) = connected_professional().await?;
    let slot = |id: &str| {
        create!(UnlinkedGoogleSlot::factory() {
            user_id: user.id,
            google_calendar_connection_id: connection.id,
            google_event_id: id.to_owned(),
            scheduled_on: civil::date(2026, 9, 22),
        })
    };
    let moved = slot("moved").await?;
    let renamed = slot("renamed").await?;
    let cancelled = slot("cancelled").await?;
    let _http = google_lists(page(
        json!([
            { "id": "moved", "status": "confirmed", "start": { "date": "2026-09-01" }, "end": { "date": "2026-09-02" } },
            {
                "id": "renamed",
                "status": "confirmed",
                "summary": "Novo título",
                "start": { "dateTime": "2026-09-24T11:00:00-03:00" },
                "end": { "dateTime": "2026-09-24T11:30:00-03:00" },
            },
            { "id": "cancelled", "status": "cancelled" },
        ]),
        Some("tok"),
    ));

    reconcile(&connection).await?;

    assert!(UnlinkedGoogleSlot::find(moved.id).await?.is_none());
    assert!(UnlinkedGoogleSlot::find(cancelled.id).await?.is_none());
    let renamed = UnlinkedGoogleSlot::find_or_fail(renamed.id).await?;
    assert_eq!(renamed.summary.as_deref(), Some("Novo título"));
    assert_eq!(renamed.scheduled_on, civil::date(2026, 9, 24));
    assert_eq!(renamed.starts_at, Some(at("2026-09-24", "11:00")));
    assert_eq!(renamed.duration_minutes, Some(30));
    assert_eq!(slots_of(&connection).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn importing_twice_keeps_one_slot_per_event(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, _) = connected_professional().await?;
    let _http = google_lists(page(
        json!([{ "id": "once", "status": "confirmed", "start": { "date": "2026-09-22" }, "end": { "date": "2026-09-23" } }]),
        Some("tok"),
    ));

    reconcile(&connection).await?;
    reconcile(&connection).await?;

    assert_eq!(slots_of(&connection).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn an_unknown_event_with_visocares_own_id_is_no_slot(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, connection, patient) = connected_professional().await?;
    let orphan = format!("visocare{}v999", connection.id);
    let removed = format!("visocare{}v998", connection.id);
    create!(app::models::AppointmentRemoval::factory() {
        user_id: user.id,
        patient: &patient,
        procedure_id: None::<i64>,
        google_event_id: removed.clone(),
    })
    .await?;
    let _http = google_lists(page(
        json!([
            { "id": orphan, "status": "confirmed", "start": { "date": "2026-09-22" }, "end": { "date": "2026-09-23" } },
            { "id": removed, "status": "confirmed", "start": { "date": "2026-09-22" }, "end": { "date": "2026-09-23" } },
        ]),
        Some("tok"),
    ));

    reconcile(&connection).await?;

    let slots = slots_of(&connection).await?;
    assert_eq!(
        slots.len(),
        1,
        "only the event of a visit removed in Google returns as a slot"
    );
    assert_eq!(slots[0].google_event_id, removed);
    assert_eq!(Appointment::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn one_professionals_events_never_touch_anothers_slots(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, mine, _) = connected_professional().await?;
    let (other, theirs, _) = connected_professional().await?;
    let their_slot = create!(UnlinkedGoogleSlot::factory() {
        user_id: other.id,
        google_calendar_connection_id: theirs.id,
        google_event_id: "shared-id",
        summary: "Deles",
    })
    .await?;
    let _http = google_lists(page(
        json!([{ "id": "shared-id", "status": "confirmed", "summary": "Meu", "start": { "date": "2026-09-22" }, "end": { "date": "2026-09-23" } }]),
        Some("tok"),
    ));

    reconcile(&mine).await?;

    assert_eq!(slots_of(&mine).await?.len(), 1);
    let their_slot = UnlinkedGoogleSlot::find_or_fail(their_slot.id).await?;
    assert_eq!(their_slot.summary.as_deref(), Some("Deles"));
    assert_eq!(their_slot.user_id, other.id);

    Ok(())
}
