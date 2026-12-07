use app::actions::google_calendar_export::{self, SyncResult};
use app::jobs::google_calendar::{ExportAppointmentToGoogle, ExportPendingAppointmentsToGoogle};
use app::models::{
    Appointment, AppointmentOrigin, AppointmentOutcome, AppointmentRemoval, AppointmentRemovalReason,
    GoogleCalendarConnection, GoogleCalendarConnectionStatus, Patient, User,
};
use laravel::http::Method;
use laravel::http::client::{self, FakeResponse, Request};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::civil;

const CALENDAR: &str = "cal-1@group.calendar.google.com";
const EVENTS_URL: &str = "https://www.googleapis.com/calendar/v3/calendars/cal-1%40group.calendar.google.com/events";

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

async fn visit(patient: &Patient, day: civil::Date, time: Option<(i8, i8)>) -> laravel::Result<Appointment> {
    create!(Appointment::factory().on(day, time.map(|(hour, minute)| civil::time(hour, minute, 0, 0))) {
        user_id: patient.user_id.unwrap_or_default(),
        patient: patient,
        google_sync_pending_at: laravel::now(),
    })
    .await
}

async fn exported(
    patient: &Patient,
    connection: &GoogleCalendarConnection,
    day: civil::Date,
) -> laravel::Result<Appointment> {
    let appointment = visit(patient, day, Some((14, 0))).await?;
    let starts_at = appointment.starts_at;

    let mut appointment = appointment;
    laravel::model::update!(appointment {
        google_calendar_id: Some(CALENDAR.to_owned()),
        google_event_id: Some(format!("visocare{}v{}", connection.id, appointment.id)),
        google_etag: Some("\"e1\"".to_owned()),
        google_synced_scheduled_on: Some(day),
        google_synced_starts_at: starts_at,
        google_synced_duration_minutes: Some(60_i16),
        google_sync_pending_at: None::<laravel::time::Timestamp>,
    })
    .await?;

    Ok(appointment)
}

/// Google storing whatever it is sent.
fn stored(_: &Request) -> FakeResponse {
    client::response().json(json!({ "id": "visocare-fake", "etag": "\"e1\"" }))
}

fn booking(patient: &Patient, date: &str, time: &str, visit_type: &str, category: &str) -> Vec<(&'static str, String)> {
    vec![
        ("patient_id", patient.id.to_string()),
        ("scheduled_on", date.to_owned()),
        ("starts_at", time.to_owned()),
        ("duration_minutes", "60".to_owned()),
        ("visit_type", visit_type.to_owned()),
        ("category", category.to_owned()),
    ]
}

fn sent_with(request: &Request, method: Method) -> bool {
    request.method() == method && request.url().contains("/calendar/v3/")
}

#[laravel::test]
async fn booking_a_visit_exports_one_event_with_only_the_agreed_fields(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, connection, patient) = connected_professional().await?;
    let http = client::fake()
        .with("calendar/v3/calendars/*/events", stored)
        .prevent_stray_requests();

    app.post("/appointments")
        .acting_as(&user)
        .from("/agenda")
        .form(booking(
            &patient,
            "2026-09-21",
            "14:00",
            "procedimento",
            "toxina_botulinica",
        ))
        .await
        .assert_redirect_back_without_errors();

    let appointment = Appointment::query()
        .filter(Appointment::patient_id.eq(patient.id))
        .first()
        .await?
        .expect("booked");
    let event_id = format!("visocare{}v{}", connection.id, appointment.id);

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        let body = request.data();
        let mut keys: Vec<_> = body
            .as_object()
            .map(|body| body.keys().cloned().collect())
            .unwrap_or_default();
        keys.sort();

        request.method() == Method::POST
            && request.url() == EVENTS_URL
            && keys == ["description", "end", "id", "start", "summary"]
            && body["id"] == event_id.as_str()
            && body["summary"] == "Heloísa Brandão · Toxina Botulínica"
            && body["description"] == "Abrir no VisoCare: http://localhost/inicio"
            && body["start"] == json!({ "dateTime": "2026-09-21T14:00:00-03:00", "timeZone": "America/Sao_Paulo" })
            && body["end"] == json!({ "dateTime": "2026-09-21T15:00:00-03:00", "timeZone": "America/Sao_Paulo" })
    });

    assert_eq!(appointment.google_calendar_id.as_deref(), Some(CALENDAR));
    assert_eq!(appointment.google_event_id.as_deref(), Some("visocare-fake"));
    assert_eq!(appointment.google_etag.as_deref(), Some("\"e1\""));
    assert_eq!(appointment.google_synced_starts_at, appointment.starts_at);
    assert_eq!(appointment.google_synced_scheduled_on, Some(civil::date(2026, 9, 21)));
    assert!(appointment.google_synced_at.is_some());
    assert!(appointment.google_sync_pending_at.is_none());

    Ok(())
}

#[laravel::test]
async fn a_visit_without_category_is_titled_by_its_visit_type(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, _, patient) = connected_professional().await?;
    let http = client::fake()
        .with("calendar/v3/calendars/*/events", stored)
        .prevent_stray_requests();

    app.post("/appointments")
        .acting_as(&user)
        .from("/agenda")
        .form(booking(&patient, "2026-09-21", "14:00", "avaliacao", ""))
        .await
        .assert_redirect_back_without_errors();

    http.assert_sent_count(1);
    http.assert_sent(|request| request.data()["summary"] == "Heloísa Brandão · Avaliação");

    Ok(())
}

#[laravel::test]
async fn rescheduling_an_exported_visit_patches_its_event(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, connection, patient) = connected_professional().await?;
    let appointment = exported(&patient, &connection, civil::date(2026, 9, 21)).await?;
    let http = client::fake()
        .with("calendar/v3/calendars/*/events/*", stored)
        .prevent_stray_requests();

    app.put(format!("/appointments/{}", appointment.id))
        .acting_as(&user)
        .from("/agenda")
        .form(booking(&patient, "2026-09-22", "15:30", "procedimento", ""))
        .await
        .assert_redirect_back_without_errors();

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        request.method() == Method::PATCH
            && request.url() == format!("{EVENTS_URL}/visocare{}v{}", connection.id, appointment.id)
            && request.data()["start"]["dateTime"] == "2026-09-22T15:30:00-03:00"
            && request.data()["end"]["dateTime"] == "2026-09-22T16:30:00-03:00"
            && request.data().get("id").is_none()
    });

    let appointment = Appointment::find_or_fail(appointment.id).await?;
    assert_eq!(appointment.google_synced_scheduled_on, Some(civil::date(2026, 9, 22)));
    assert_eq!(appointment.google_synced_starts_at, appointment.starts_at);
    assert_eq!(appointment.google_event_id.as_deref(), Some("visocare-fake"));
    assert!(appointment.google_sync_pending_at.is_none());

    Ok(())
}

#[laravel::test]
async fn dragging_an_exported_visit_patches_its_event(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, connection, patient) = connected_professional().await?;
    let appointment = exported(&patient, &connection, civil::date(2026, 9, 18)).await?;
    let http = client::fake()
        .with("calendar/v3/calendars/*/events/*", stored)
        .prevent_stray_requests();

    app.post(format!("/appointments/{}/moves", appointment.id))
        .acting_as(&user)
        .from("/agenda")
        .form([("scheduled_on", "2026-09-19"), ("starts_at", "09:15")])
        .await
        .assert_redirect_back_without_errors();

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        sent_with(request, Method::PATCH) && request.data()["start"]["dateTime"] == "2026-09-19T09:15:00-03:00"
    });

    Ok(())
}

#[laravel::test]
async fn cancelling_an_exported_visit_deletes_its_event(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, connection, patient) = connected_professional().await?;
    let appointment = exported(&patient, &connection, civil::date(2026, 9, 21)).await?;
    let http = client::fake()
        .with("calendar/v3/calendars/*/events/*", 204)
        .prevent_stray_requests();

    app.post(format!("/appointments/{}/outcome", appointment.id))
        .acting_as(&user)
        .from("/agenda")
        .form([("outcome", "cancelado")])
        .await
        .assert_redirect_back_without_errors();

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        request.method() == Method::DELETE
            && request.url() == format!("{EVENTS_URL}/visocare{}v{}", connection.id, appointment.id)
    });

    let appointment = Appointment::find_or_fail(appointment.id).await?;
    assert_eq!(appointment.outcome, Some(AppointmentOutcome::Cancelado));
    assert!(appointment.google_event_id.is_none());
    assert!(appointment.google_calendar_id.is_none());
    assert!(appointment.google_synced_scheduled_on.is_none());
    assert!(appointment.google_sync_pending_at.is_none());

    Ok(())
}

#[laravel::test]
async fn a_delete_answered_404_still_counts_as_done(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let mut appointment = exported(&patient, &connection, civil::date(2026, 9, 21)).await?;
    laravel::model::update!(appointment {
        outcome: AppointmentOutcome::Cancelado,
        google_sync_pending_at: laravel::now(),
    })
    .await?;
    let _http = client::fake().with("calendar/v3/calendars/*/events/*", 404);

    assert_eq!(
        google_calendar_export::sync_appointment(&mut appointment).await?,
        SyncResult::Deleted
    );

    let appointment = Appointment::find_or_fail(appointment.id).await?;
    assert!(appointment.google_event_id.is_none());
    assert!(appointment.google_sync_pending_at.is_none());

    Ok(())
}

#[laravel::test]
async fn cancelling_a_visit_never_exported_sends_nothing(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, _, patient) = connected_professional().await?;
    let appointment = visit(&patient, civil::date(2026, 9, 21), Some((14, 0))).await?;
    let http = client::fake().prevent_stray_requests();

    app.post(format!("/appointments/{}/outcome", appointment.id))
        .acting_as(&user)
        .from("/agenda")
        .form([("outcome", "cancelado")])
        .await
        .assert_redirect_back_without_errors();

    http.assert_nothing_sent();
    assert!(
        Appointment::find_or_fail(appointment.id)
            .await?
            .google_sync_pending_at
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn undoing_a_cancellation_recovers_the_event_left_at_google(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, connection, patient) = connected_professional().await?;
    let mut appointment = visit(&patient, civil::date(2026, 9, 21), Some((14, 0))).await?;
    laravel::model::update!(appointment {
        outcome: AppointmentOutcome::Cancelado,
        outcome_at: laravel::now(),
        google_sync_pending_at: None::<laravel::time::Timestamp>,
    })
    .await?;
    let event_id = format!("visocare{}v{}", connection.id, appointment.id);
    let http = client::fake()
        .with("calendar/v3/calendars/*/events*", |request: &Request| {
            if request.method() == Method::POST {
                client::response().status(409)
            } else {
                client::response().json(json!({ "id": "visocare-recovered", "etag": "\"e2\"" }))
            }
        })
        .prevent_stray_requests();

    app.delete(format!("/appointments/{}/outcome", appointment.id))
        .acting_as(&user)
        .from("/agenda")
        .await
        .assert_redirect_back_without_errors();

    http.assert_sent_count(2);
    http.assert_sent(|request| request.method() == Method::POST && request.data()["id"] == event_id.as_str());
    http.assert_sent(|request| {
        request.method() == Method::PATCH
            && request.url() == format!("{EVENTS_URL}/{event_id}")
            && request.data()["status"] == "confirmed"
    });

    let appointment = Appointment::find_or_fail(appointment.id).await?;
    assert_eq!(appointment.google_event_id.as_deref(), Some("visocare-recovered"));
    assert!(appointment.outcome.is_none());

    Ok(())
}

#[laravel::test]
async fn undoing_a_past_cancellation_sends_nothing(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, _, patient) = connected_professional().await?;
    let appointment =
        create!(Appointment::factory().on(civil::date(2026, 9, 10), Some(civil::time(14, 0, 0, 0))).cancelled() {
            user_id: user.id,
            patient: &patient,
        })
        .await?;
    let http = client::fake().prevent_stray_requests();

    app.delete(format!("/appointments/{}/outcome", appointment.id))
        .acting_as(&user)
        .from("/agenda")
        .await
        .assert_redirect_back_without_errors();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn recording_attendance_or_a_no_show_queues_no_export(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, _, patient) = connected_professional().await?;
    let queue = queue::fake();

    for outcome in ["compareceu", "faltou"] {
        let appointment = visit(&patient, civil::date(2026, 9, 18), Some((9, 0))).await?;

        app.post(format!("/appointments/{}/outcome", appointment.id))
            .acting_as(&user)
            .from("/agenda")
            .form([("outcome", outcome)])
            .await
            .assert_redirect_back_without_errors();
    }

    queue.assert_not_pushed::<ExportAppointmentToGoogle>();

    Ok(())
}

#[laravel::test]
async fn booking_with_an_active_connection_queues_one_export(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, _, patient) = connected_professional().await?;
    let queue = queue::fake();

    app.post("/appointments")
        .acting_as(&user)
        .from("/agenda")
        .form(booking(&patient, "2026-09-21", "14:00", "procedimento", ""))
        .await
        .assert_redirect_back_without_errors();

    queue.assert_pushed_times::<ExportAppointmentToGoogle>(1);

    Ok(())
}

#[laravel::test]
async fn without_an_active_connection_no_export_is_queued(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let paused = User::factory().create().await?;
    create!(GoogleCalendarConnection::factory() {
        user_id: paused.id,
        google_calendar_id: CALENDAR,
        status: GoogleCalendarConnectionStatus::Paused,
    })
    .await?;
    let paused_patient = create!(Patient::factory() { user: &paused }).await?;
    let queue = queue::fake();

    for (professional, patient) in [(&user, &patient), (&paused, &paused_patient)] {
        app.post("/appointments")
            .acting_as(professional)
            .from("/agenda")
            .form(booking(patient, "2026-09-21", "14:00", "procedimento", ""))
            .await
            .assert_redirect_back_without_errors();
    }

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn running_the_sync_twice_inserts_once(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, _, patient) = connected_professional().await?;
    let mut appointment = visit(&patient, civil::date(2026, 9, 21), Some((14, 0))).await?;
    let http = client::fake().with("calendar/v3/calendars/*/events*", stored);

    assert_eq!(
        google_calendar_export::sync_appointment(&mut appointment).await?,
        SyncResult::Exported
    );
    let mut appointment = Appointment::find_or_fail(appointment.id).await?;
    assert_eq!(
        google_calendar_export::sync_appointment(&mut appointment).await?,
        SyncResult::Updated
    );

    http.assert_sent_count(2);
    assert_eq!(
        http.sent()
            .iter()
            .filter(|request| request.method() == Method::POST)
            .count(),
        1
    );

    Ok(())
}

#[laravel::test]
async fn a_patch_answered_404_removes_the_visit_deleted_in_google(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, connection, patient) = connected_professional().await?;
    let mut appointment = exported(&patient, &connection, civil::date(2026, 9, 21)).await?;
    let http = client::fake()
        .with("calendar/v3/calendars/*/events/*", 404)
        .with("calendar/v3/calendars/*", json!({ "id": CALENDAR }))
        .prevent_stray_requests();

    assert_eq!(
        google_calendar_export::sync_appointment(&mut appointment).await?,
        SyncResult::DeletedInGoogle
    );

    http.assert_sent_count(2);
    assert!(Appointment::find(appointment.id).await?.is_none());

    let removal = AppointmentRemoval::query()
        .filter(AppointmentRemoval::user_id.eq(user.id))
        .first()
        .await?
        .expect("a removal snapshot");
    assert_eq!(removal.appointment_id, appointment.id);
    assert_eq!(removal.reason, AppointmentRemovalReason::DeletedInGoogle);
    assert_eq!(removal.google_event_id, appointment.google_event_id);
    assert_eq!(removal.scheduled_on, civil::date(2026, 9, 21));
    assert_eq!(
        GoogleCalendarConnection::find_or_fail(connection.id).await?.status,
        GoogleCalendarConnectionStatus::Active
    );

    Ok(())
}

#[laravel::test]
async fn a_patch_answered_410_with_the_calendar_gone_pauses_syncing(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let mut appointment = exported(&patient, &connection, civil::date(2026, 9, 21)).await?;
    laravel::model::update!(appointment {
        google_sync_pending_at: laravel::now()
    })
    .await?;
    let _http = client::fake()
        .with("calendar/v3/calendars/*/events/*", 410)
        .with("calendar/v3/calendars/*", 404);

    assert_eq!(
        google_calendar_export::sync_appointment(&mut appointment).await?,
        SyncResult::Skipped
    );

    let connection = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    assert_eq!(connection.status, GoogleCalendarConnectionStatus::CalendarDeleted);
    let appointment = Appointment::find_or_fail(appointment.id).await?;
    assert!(appointment.google_sync_pending_at.is_some());
    assert_eq!(AppointmentRemoval::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_past_visit_is_never_exported(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, _, patient) = connected_professional().await?;
    let http = client::fake().prevent_stray_requests();

    app.post("/appointments")
        .acting_as(&user)
        .from("/agenda")
        .form(booking(&patient, "2026-09-10", "14:00", "procedimento", ""))
        .await
        .assert_redirect_back_without_errors();

    http.assert_nothing_sent();
    let appointment = Appointment::query()
        .filter(Appointment::patient_id.eq(patient.id))
        .first()
        .await?
        .expect("booked");
    assert!(appointment.google_sync_pending_at.is_none());

    Ok(())
}

#[laravel::test]
async fn a_backfilled_visit_is_never_exported(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, _, patient) = connected_professional().await?;
    let mut appointment = visit(&patient, civil::date(2026, 9, 10), None).await?;
    laravel::model::update!(appointment {
        origin: AppointmentOrigin::Backfill
    })
    .await?;
    let http = client::fake().prevent_stray_requests();

    assert_eq!(
        google_calendar_export::sync_appointment(&mut appointment).await?,
        SyncResult::Skipped
    );
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn an_untimed_visit_is_exported_as_an_all_day_event(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, _, patient) = connected_professional().await?;
    let appointment = visit(&patient, civil::date(2026, 9, 18), None).await?;
    let http = client::fake()
        .with("calendar/v3/calendars/*/events", stored)
        .prevent_stray_requests();

    app.job(ExportAppointmentToGoogle {
        appointment_id: appointment.id,
    })
    .await
    .assert_succeeded();

    http.assert_sent(|request| {
        request.data()["start"] == json!({ "date": "2026-09-18" })
            && request.data()["end"] == json!({ "date": "2026-09-19" })
    });

    Ok(())
}

#[laravel::test]
async fn a_paused_connection_skips_and_keeps_the_flag(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let mut connection = connection;
    laravel::model::update!(connection {
        status: GoogleCalendarConnectionStatus::Paused
    })
    .await?;
    let mut appointment = visit(&patient, civil::date(2026, 9, 21), Some((14, 0))).await?;
    let http = client::fake().prevent_stray_requests();

    assert_eq!(
        google_calendar_export::sync_appointment(&mut appointment).await?,
        SyncResult::Skipped
    );

    http.assert_nothing_sent();
    assert!(
        Appointment::find_or_fail(appointment.id)
            .await?
            .google_sync_pending_at
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn the_pending_sweep_exports_upcoming_visits_and_deletes_cancelled_events(
    app: Application,
) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let other = User::factory().create().await?;
    let other_patient = create!(Patient::factory() { user: &other, name: "Paciente de Outro Profissional" }).await?;
    visit(&other_patient, civil::date(2026, 9, 25), Some((10, 0))).await?;

    let yesterday = visit(&patient, civil::date(2026, 9, 17), Some((10, 0))).await?;
    visit(&patient, civil::date(2026, 9, 18), None).await?;
    visit(&patient, civil::date(2026, 9, 25), Some((10, 0))).await?;
    let mut cancelled = visit(&patient, civil::date(2026, 9, 25), Some((11, 0))).await?;
    laravel::model::update!(cancelled {
        outcome: AppointmentOutcome::Cancelado,
        google_calendar_id: Some(CALENDAR.to_owned()),
        google_event_id: Some("visocare-old".to_owned()),
    })
    .await?;
    let archived = create!(Patient::factory() { user_id: connection.user_id }).await?;
    visit(&archived, civil::date(2026, 9, 25), Some((12, 0))).await?;
    let mut archived = archived;
    laravel::model::update!(archived {
        deleted_at: laravel::now()
    })
    .await?;

    let http = client::fake()
        .with("calendar/v3/calendars/*/events/*", 204)
        .with("calendar/v3/calendars/*/events", stored)
        .prevent_stray_requests();

    app.job(ExportPendingAppointmentsToGoogle {
        connection_id: connection.id,
    })
    .await
    .assert_succeeded();

    assert_eq!(
        http.sent()
            .iter()
            .filter(|request| request.method() == Method::POST)
            .count(),
        2
    );
    assert_eq!(
        http.sent()
            .iter()
            .filter(|request| request.method() == Method::DELETE)
            .count(),
        1
    );
    http.assert_not_sent(|request| String::from_utf8_lossy(request.body()).contains("Paciente de Outro Profissional"));

    let yesterday = Appointment::find_or_fail(yesterday.id).await?;
    assert!(yesterday.google_event_id.is_none());
    assert!(Appointment::find_or_fail(cancelled.id).await?.google_event_id.is_none());

    Ok(())
}

#[laravel::test(app = configured)]
async fn an_expired_token_is_refreshed_once_before_exporting(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let mut connection = connection;
    laravel::model::update!(connection {
        access_token_expires_at: laravel::now().minus(1.hours()).timestamp(),
    })
    .await?;
    let appointment = visit(&patient, civil::date(2026, 9, 21), Some((14, 0))).await?;
    let http = client::fake()
        .with(
            "www.googleapis.com/oauth2/v4/token",
            json!({ "access_token": "fresh-access", "expires_in": 3600, "token_type": "Bearer" }),
        )
        .with("calendar/v3/calendars/*/events", stored)
        .prevent_stray_requests();

    app.job(ExportAppointmentToGoogle {
        appointment_id: appointment.id,
    })
    .await
    .assert_succeeded();

    assert_eq!(
        http.sent()
            .iter()
            .filter(|request| request.url().contains("oauth2"))
            .count(),
        1
    );
    http.assert_sent(|request| {
        sent_with(request, Method::POST) && request.has_header("authorization", "Bearer fresh-access")
    });

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_revoked_grant_pauses_syncing_and_the_job_finishes(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let mut connection = connection;
    laravel::model::update!(connection {
        access_token_expires_at: laravel::now().minus(1.hours()).timestamp(),
    })
    .await?;
    let appointment = visit(&patient, civil::date(2026, 9, 21), Some((14, 0))).await?;
    let http = client::fake()
        .with(
            "www.googleapis.com/oauth2/v4/token",
            client::response().status(400).json(json!({ "error": "invalid_grant" })),
        )
        .prevent_stray_requests();

    app.job(ExportAppointmentToGoogle {
        appointment_id: appointment.id,
    })
    .await
    .assert_succeeded();

    http.assert_not_sent(|request| request.url().contains("calendar/v3"));
    assert_eq!(
        GoogleCalendarConnection::find_or_fail(connection.id).await?.status,
        GoogleCalendarConnectionStatus::Paused
    );
    assert!(
        Appointment::find_or_fail(appointment.id)
            .await?
            .google_sync_pending_at
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn a_rejected_token_is_marked_expired_and_the_job_fails_for_a_retry(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, connection, patient) = connected_professional().await?;
    let appointment = visit(&patient, civil::date(2026, 9, 21), Some((14, 0))).await?;
    let _http = client::fake().with("calendar/v3/calendars/*/events", 401);

    app.job(ExportAppointmentToGoogle {
        appointment_id: appointment.id,
    })
    .await
    .assert_failed();

    let connection = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    assert!(connection.access_token_expires_at <= laravel::now().timestamp());
    assert!(
        Appointment::find_or_fail(appointment.id)
            .await?
            .google_sync_pending_at
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn nothing_but_the_name_and_visit_leaves_for_google(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (user, _, _) = connected_professional().await?;
    let patient = create!(Patient::factory() {
        user: &user,
        name: "Ana Sigilo",
        phone: "11987654321",
        cpf: "12345678909",
        notes: "alergia a lidocaína",
    })
    .await?;
    let appointment = visit(&patient, civil::date(2026, 9, 21), Some((14, 0))).await?;
    let http = client::fake().with("calendar/v3/calendars/*/events", stored);

    app.job(ExportAppointmentToGoogle {
        appointment_id: appointment.id,
    })
    .await
    .assert_succeeded();

    for secret in ["11987654321", "12345678909", "lidocaína"] {
        http.assert_not_sent(|request| String::from_utf8_lossy(request.body()).contains(secret));
    }

    Ok(())
}

#[laravel::test]
async fn a_visit_of_an_archived_patient_is_skipped(app: Application) -> laravel::Result<()> {
    friday(&app)?;
    let (_, _, patient) = connected_professional().await?;
    let mut appointment = visit(&patient, civil::date(2026, 9, 21), Some((14, 0))).await?;
    let mut patient = patient;
    laravel::model::update!(patient {
        deleted_at: laravel::now()
    })
    .await?;
    let http = client::fake().prevent_stray_requests();

    assert_eq!(
        google_calendar_export::sync_appointment(&mut appointment).await?,
        SyncResult::Skipped
    );

    http.assert_nothing_sent();
    assert!(
        Appointment::find_or_fail(appointment.id)
            .await?
            .google_sync_pending_at
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn a_missing_appointment_is_nothing_to_export(app: Application) -> laravel::Result<()> {
    let http = client::fake().prevent_stray_requests();

    app.job(ExportAppointmentToGoogle {
        appointment_id: 999_999,
    })
    .await
    .assert_succeeded();

    http.assert_nothing_sent();

    Ok(())
}
