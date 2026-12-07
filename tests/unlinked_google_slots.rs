use app::jobs::google_calendar::ExportAppointmentToGoogle;
use app::models::{
    Appointment, AppointmentOrigin, AppointmentVisitType, GoogleCalendarConnection, Patient, ProcedureCategory,
    UnlinkedGoogleSlot, User,
};
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::Value;

const CALENDAR: &str = "cal-slots@group.calendar.google.com";

/// Wednesday 16 September 2026, 10:00 in São Paulo.
fn wednesday(app: &Application) -> laravel::Result<()> {
    app.travel_to(civil::date(2026, 9, 16).at(10, 0, 0, 0).in_tz("America/Sao_Paulo")?);

    Ok(())
}

fn configured() -> Application {
    app::testing::configure()
        .with_env("GOOGLE_CLIENT_ID", "test-client-id.apps.googleusercontent.com")
        .with_env("GOOGLE_CLIENT_SECRET", "test-client-secret")
        .create()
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
    let patient = create!(Patient::factory() { user: &user, name: "Rafaela Moura" }).await?;

    Ok((user, connection, patient))
}

async fn slot(
    connection: &GoogleCalendarConnection,
    summary: Option<&str>,
    day: &str,
    time: Option<&str>,
) -> laravel::Result<UnlinkedGoogleSlot> {
    create!(UnlinkedGoogleSlot::factory() {
        user_id: connection.user_id,
        google_calendar_connection_id: connection.id,
        summary: summary.map(str::to_owned),
        scheduled_on: day.parse::<civil::Date>()?,
        starts_at: time.map(|time| at(day, time)),
    })
    .await
}

fn link(patient: &Patient, visit_type: &str, category: &str) -> Vec<(&'static str, String)> {
    vec![
        ("patient_id", patient.id.to_string()),
        ("visit_type", visit_type.to_owned()),
        ("category", category.to_owned()),
    ]
}

#[laravel::test]
async fn the_dashboard_shows_the_days_own_slots(app: Application) -> laravel::Result<()> {
    wednesday(&app)?;
    let (user, connection, patient) = connected_professional().await?;
    create!(Appointment::factory().on(civil::date(2026, 9, 16), Some(civil::time(10, 0, 0, 0))) {
        user: &user,
        patient: &patient,
    })
    .await?;
    let timed = slot(&connection, Some("Consulta particular"), "2026-09-16", Some("10:30")).await?;
    let untimed = slot(&connection, None, "2026-09-16", None).await?;
    slot(&connection, Some("Amanhã"), "2026-09-17", Some("09:00")).await?;
    let (_, theirs, _) = connected_professional().await?;
    slot(&theirs, Some("De outra profissional"), "2026-09-16", Some("11:00")).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .has_count("agenda.timed", 2)
        .equals("agenda.timed.0.type", "appointment")
        .equals("agenda.timed.0.columns", 2)
        .first("agenda.timed", |entry| {
            entry.equals("appointment.patientName", "Rafaela Moura").etc()
        })
        .equals("agenda.timed.1.type", "slot")
        .equals("agenda.timed.1.top", 630)
        .equals("agenda.timed.1.height", 60)
        .equals("agenda.timed.1.column", 1)
        .equals("agenda.timed.1.slot.id", timed.id)
        .equals("agenda.timed.1.slot.title", "Consulta particular")
        .equals("agenda.timed.1.slot.time", "10:30")
        .has_count("agenda.allDay", 0)
        .has_count("agenda.allDaySlots", 1)
        .equals("agenda.allDaySlots.0.id", untimed.id)
        .equals("agenda.allDaySlots.0.title", "Sem título")
        .equals("agenda.allDaySlots.0.time", Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_week_grid_places_timed_slots_after_the_visits(app: Application) -> laravel::Result<()> {
    wednesday(&app)?;
    let (user, connection, patient) = connected_professional().await?;
    let visit = create!(Appointment::factory().on(civil::date(2026, 9, 17), Some(civil::time(9, 0, 0, 0))) {
        user: &user,
        patient: &patient,
    })
    .await?;
    let untimed = slot(&connection, Some("Bloqueio"), "2026-09-17", None).await?;
    let timed = slot(&connection, Some("Slot Um"), "2026-09-17", Some("11:00")).await?;
    slot(&connection, Some("Próxima semana"), "2026-09-21", Some("09:00")).await?;
    let (_, theirs, _) = connected_professional().await?;
    slot(&theirs, Some("Deles"), "2026-09-17", Some("09:00")).await?;

    app.get("/agenda")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("agenda/Index")
        .equals("isEmpty", false)
        .has_count("weeks.0.4.entries", 3)
        .equals("weeks.0.4.entries.0.type", "appointment")
        .equals("weeks.0.4.entries.0.id", visit.id)
        .equals("weeks.0.4.entries.1.type", "slot")
        .equals("weeks.0.4.entries.1.id", untimed.id)
        .equals("weeks.0.4.entries.1.placement", Value::Null)
        .equals("weeks.0.4.entries.2.type", "slot")
        .equals("weeks.0.4.entries.2.id", timed.id)
        .equals("weeks.0.4.entries.2.title", "Slot Um")
        .equals("weeks.0.4.entries.2.time", "11:00")
        .equals("weeks.0.4.entries.2.durationMinutes", 60)
        .equals("weeks.0.4.entries.2.placement.top", 660)
        .equals("weeks.0.4.entries.2.placement.height", 60);

    Ok(())
}

#[laravel::test]
async fn a_slot_alone_keeps_the_empty_state_away(app: Application) -> laravel::Result<()> {
    wednesday(&app)?;
    let (user, connection, _) = connected_professional().await?;
    slot(&connection, Some("Sozinho"), "2026-09-17", None).await?;

    app.get("/agenda")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("isEmpty", false);

    Ok(())
}

#[laravel::test]
async fn the_thirty_day_grid_and_day_detail_list_slots_after_visits(app: Application) -> laravel::Result<()> {
    wednesday(&app)?;
    let (user, connection, patient) = connected_professional().await?;
    create!(Appointment::factory().on(civil::date(2026, 9, 17), Some(civil::time(9, 0, 0, 0))) {
        user: &user,
        patient: &patient,
    })
    .await?;
    let first = slot(&connection, Some("Slot Um"), "2026-09-17", Some("10:00")).await?;
    let second = slot(&connection, Some("Slot Dois"), "2026-09-17", Some("11:00")).await?;
    slot(&connection, Some("Ontem"), "2026-09-15", Some("09:00")).await?;

    app.get("/agenda?view=next_30_days&detalhe=2026-09-17")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("weeks.0.2.inRange", false)
        .has_count("weeks.0.2.entries", 0)
        .has_count("weeks.0.4.entries", 3)
        .equals("weeks.0.4.entries.0.type", "appointment")
        .equals("weeks.0.4.entries.1.id", first.id)
        .equals("weeks.0.4.entries.2.id", second.id)
        .equals("weeks.0.4.entries.2.placement", Value::Null)
        .has_count("dayDetail.appointments", 1)
        .has_count("dayDetail.unlinkedSlots", 2)
        .equals("dayDetail.unlinkedSlots.0.title", "Slot Um")
        .equals("dayDetail.unlinkedSlots.0.time", "10:00")
        .equals("dayDetail.unlinkedSlots.1.title", "Slot Dois");

    Ok(())
}

#[laravel::test]
async fn linking_a_slot_turns_it_into_the_patients_appointment(app: Application) -> laravel::Result<()> {
    wednesday(&app)?;
    let (user, connection, patient) = connected_professional().await?;
    let slot = create!(UnlinkedGoogleSlot::factory() {
        user_id: user.id,
        google_calendar_connection_id: connection.id,
        google_event_id: "abc123",
        google_etag: "\"e-slot\"",
        summary: "Consulta particular",
        scheduled_on: civil::date(2026, 9, 22),
        starts_at: at("2026-09-22", "10:00"),
        duration_minutes: 45,
    })
    .await?;
    let queue = queue::fake();

    app.post(format!("/unlinked-google-slots/{}/links", slot.id))
        .acting_as(&user)
        .from("/agenda")
        .form(link(&patient, "avaliacao", ""))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("agenda/Index")
        .flash("toast", "Paciente vinculado.");

    assert!(UnlinkedGoogleSlot::find(slot.id).await?.is_none());

    let appointment = Appointment::query()
        .filter(Appointment::patient_id.eq(patient.id))
        .first()
        .await?
        .expect("linked");
    assert_eq!(appointment.user_id, user.id);
    assert_eq!(appointment.origin, AppointmentOrigin::LinkedFromGoogle);
    assert_eq!(appointment.visit_type, AppointmentVisitType::Avaliacao);
    assert_eq!(appointment.category, None);
    assert_eq!(appointment.scheduled_on, civil::date(2026, 9, 22));
    assert_eq!(appointment.starts_at, Some(at("2026-09-22", "10:00")));
    assert_eq!(appointment.duration_minutes, 45);
    assert_eq!(appointment.google_calendar_id.as_deref(), Some(CALENDAR));
    assert_eq!(appointment.google_event_id.as_deref(), Some("abc123"));
    assert_eq!(appointment.google_etag.as_deref(), Some("\"e-slot\""));
    assert_eq!(appointment.google_synced_scheduled_on, Some(civil::date(2026, 9, 22)));
    assert_eq!(appointment.google_synced_starts_at, Some(at("2026-09-22", "10:00")));
    assert_eq!(appointment.google_synced_duration_minutes, Some(45));
    assert!(appointment.google_synced_at.is_some());
    assert!(appointment.google_sync_pending_at.is_some());

    queue.assert_pushed_times::<ExportAppointmentToGoogle>(1);

    Ok(())
}

#[laravel::test]
async fn an_untimed_slot_without_a_length_becomes_an_hour_long_untimed_visit(app: Application) -> laravel::Result<()> {
    wednesday(&app)?;
    let (user, connection, patient) = connected_professional().await?;
    let slot = create!(UnlinkedGoogleSlot::factory() {
        user_id: user.id,
        google_calendar_connection_id: connection.id,
        scheduled_on: civil::date(2026, 9, 25),
        starts_at: None::<Timestamp>,
        duration_minutes: None::<i16>,
    })
    .await?;
    let _queue = queue::fake();

    app.post(format!("/unlinked-google-slots/{}/links", slot.id))
        .acting_as(&user)
        .from("/agenda")
        .form(link(&patient, "procedimento", "toxina_botulinica"))
        .await
        .assert_redirect_back_without_errors();

    let appointment = Appointment::query()
        .filter(Appointment::patient_id.eq(patient.id))
        .first()
        .await?
        .expect("linked");
    assert_eq!(appointment.starts_at, None);
    assert_eq!(appointment.duration_minutes, 60);
    assert_eq!(appointment.category, Some(ProcedureCategory::BotulinumToxin));

    Ok(())
}

#[laravel::test(app = configured)]
async fn the_linked_event_is_renamed_in_place_at_google(app: Application) -> laravel::Result<()> {
    wednesday(&app)?;
    let (user, connection, patient) = connected_professional().await?;
    let slot = create!(UnlinkedGoogleSlot::factory() {
        user_id: user.id,
        google_calendar_connection_id: connection.id,
        google_event_id: "abc123",
        scheduled_on: civil::date(2026, 9, 22),
        starts_at: at("2026-09-22", "10:00"),
    })
    .await?;
    let http = client::fake()
        .with("calendar/v3/calendars/*/events/*", |_: &Request| {
            client::response().json(json!({ "id": "abc123", "etag": "\"e-linked\"" }))
        })
        .prevent_stray_requests();

    app.post(format!("/unlinked-google-slots/{}/links", slot.id))
        .acting_as(&user)
        .from("/agenda")
        .form(link(&patient, "procedimento", "lips_filling"))
        .await
        .assert_redirect_back_without_errors();

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        request.method() == Method::PATCH
            && request.url().ends_with("/events/abc123")
            && request.data()["summary"] == "Rafaela Moura · Preenchimento Labial"
    });

    let appointment = Appointment::query()
        .filter(Appointment::patient_id.eq(patient.id))
        .first()
        .await?
        .expect("linked");
    assert_eq!(appointment.google_etag.as_deref(), Some("\"e-linked\""));
    assert!(appointment.google_sync_pending_at.is_none());

    Ok(())
}

#[laravel::test]
async fn a_slot_already_linked_or_gone_is_reported_on_the_dialog(app: Application) -> laravel::Result<()> {
    let (user, connection, patient) = connected_professional().await?;
    let gone = slot(&connection, Some("Removido"), "2026-09-22", Some("10:00")).await?;
    let gone_id = gone.id;
    gone.delete().await?;

    app.post(format!("/unlinked-google-slots/{gone_id}/links"))
        .acting_as(&user)
        .from("/agenda")
        .form(link(&patient, "procedimento", ""))
        .await
        .assert_redirect_back_with_errors(&["slot"]);

    assert_eq!(Appointment::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn another_professionals_slot_is_refused(app: Application) -> laravel::Result<()> {
    let (user, _, patient) = connected_professional().await?;
    let (_, theirs, _) = connected_professional().await?;
    let their_slot = slot(&theirs, Some("Deles"), "2026-09-22", Some("10:00")).await?;
    let queue = queue::fake();

    app.post(format!("/unlinked-google-slots/{}/links", their_slot.id))
        .acting_as(&user)
        .from("/agenda")
        .form(link(&patient, "procedimento", ""))
        .await
        .assert_status(403);

    assert!(UnlinkedGoogleSlot::find(their_slot.id).await?.is_some());
    assert_eq!(Appointment::query().count().await?, 0);
    queue.assert_not_pushed::<ExportAppointmentToGoogle>();

    Ok(())
}

#[laravel::test]
async fn only_an_active_patient_of_the_professional_can_be_linked(app: Application) -> laravel::Result<()> {
    let (user, connection, _) = connected_professional().await?;
    let own_slot = slot(&connection, Some("Consulta"), "2026-09-22", Some("10:00")).await?;
    let (_, _, their_patient) = connected_professional().await?;
    let archived = create!(Patient::factory() {
        user: &user,
        deleted_at: laravel::now().timestamp(),
    })
    .await?;

    for patient in [&their_patient, &archived] {
        app.post(format!("/unlinked-google-slots/{}/links", own_slot.id))
            .acting_as(&user)
            .from("/agenda")
            .form(link(patient, "procedimento", ""))
            .await
            .assert_redirect_back_with_errors(&["patient_id"]);
    }

    assert!(UnlinkedGoogleSlot::find(own_slot.id).await?.is_some());
    assert_eq!(Appointment::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_dialog_needs_a_patient_and_a_known_visit_type_and_category(app: Application) -> laravel::Result<()> {
    let (user, connection, patient) = connected_professional().await?;
    let own_slot = slot(&connection, Some("Consulta"), "2026-09-22", Some("10:00")).await?;

    app.post(format!("/unlinked-google-slots/{}/links", own_slot.id))
        .acting_as(&user)
        .from("/agenda")
        .form([("patient_id", ""), ("visit_type", "procedimento"), ("category", "")])
        .await
        .assert_redirect_back_with_errors(&["patient_id"]);

    app.post(format!("/unlinked-google-slots/{}/links", own_slot.id))
        .acting_as(&user)
        .from("/agenda")
        .form([
            ("patient_id", patient.id.to_string()),
            ("visit_type", "visita".to_owned()),
            ("category", "unknown".to_owned()),
        ])
        .await
        .assert_redirect_back_with_errors(&["visit_type", "category"]);

    app.post(format!("/unlinked-google-slots/{}/links", own_slot.id))
        .acting_as(&user)
        .from("/agenda")
        .form([("patient_id", patient.id.to_string())])
        .await
        .assert_redirect_back_with_errors(&["visit_type"]);

    assert!(UnlinkedGoogleSlot::find(own_slot.id).await?.is_some());
    assert_eq!(Appointment::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) -> laravel::Result<()> {
    let (_, connection, patient) = connected_professional().await?;
    let own_slot = slot(&connection, Some("Consulta"), "2026-09-22", Some("10:00")).await?;

    app.post(format!("/unlinked-google-slots/{}/links", own_slot.id))
        .form(link(&patient, "procedimento", ""))
        .await
        .assert_redirect_to("/login");

    Ok(())
}
