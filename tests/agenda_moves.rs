use app::models::{Appointment, AppointmentOutcome, AppointmentVisitType, Patient, ProcedureCategory, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

const WEDNESDAY: civil::Date = civil::date(2026, 9, 16);
const REFUSED: &str = "Não foi possível mover este agendamento.";

fn at_brasilia(app: &Application) -> laravel::Result<()> {
    app.travel_to(WEDNESDAY.at(10, 0, 0, 0).in_tz("America/Sao_Paulo")?);

    Ok(())
}

async fn booked(user: &User, date: civil::Date, time: Option<civil::Time>) -> laravel::Result<Appointment> {
    let patient = create!(Patient::factory() { user: user, name: "Marcia Lopes" }).await?;

    create!(Appointment::factory().on(date, time) {
        user: user,
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
    })
    .await
}

fn drop_on(date: &str, time: Option<&str>) -> Vec<(&'static str, String)> {
    let mut form = vec![("scheduled_on", date.to_owned())];
    form.extend(time.map(|time| ("starts_at", time.to_owned())));
    form
}

fn drop_on_day(date: &str) -> Vec<(&'static str, String)> {
    vec![
        ("scheduled_on", date.to_owned()),
        ("starts_at", "09:00".to_owned()),
        ("keep_time", "true".to_owned()),
        ("view", "next_30_days".to_owned()),
    ]
}

fn hour(hour: i8, minute: i8) -> Option<civil::Time> {
    Some(civil::time(hour, minute, 0, 0))
}

async fn assert_untouched(appointment: &Appointment) -> laravel::Result<()> {
    let fresh = Appointment::find_or_fail(appointment.id).await?;

    assert_eq!(fresh.scheduled_on, appointment.scheduled_on);
    assert_eq!(fresh.starts_at, appointment.starts_at);
    assert_eq!(fresh.rescheduled_at, None);

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) -> laravel::Result<()> {
    let appointment = Appointment::factory().create().await?;

    app.post(format!("/appointments/{}/moves", appointment.id))
        .form(drop_on("2026-09-18", Some("15:15")))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn dropping_on_a_time_slot_reschedules_like_the_edit_dialog(app: Application) -> laravel::Result<()> {
    at_brasilia(&app)?;
    let user = User::factory().create().await?;
    let appointment = booked(&user, civil::date(2026, 9, 17), hour(14, 0)).await?;

    app.post(format!("/appointments/{}/moves", appointment.id))
        .acting_as(&user)
        .from("/agenda")
        .form(drop_on("2026-09-18", Some("15:15")))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("agenda/Index")
        .flash("toast", "Agendamento remarcado para 18/09 às 15:15.");

    let moved = Appointment::find_or_fail(appointment.id).await?;

    assert_eq!(moved.scheduled_on, civil::date(2026, 9, 18));
    assert_eq!(moved.starts_at, Some("2026-09-18T18:15:00Z".parse()?));
    assert_eq!(moved.previous_scheduled_on, Some(civil::date(2026, 9, 17)));
    assert_eq!(moved.previous_starts_at, appointment.starts_at);
    assert!(moved.rescheduled_at.is_some());
    assert_eq!(moved.duration_minutes, appointment.duration_minutes);
    assert_eq!(moved.visit_type, AppointmentVisitType::Procedimento);
    assert_eq!(moved.category, Some(ProcedureCategory::BotulinumToxin));
    assert!(moved.google_sync_pending_at.is_some());
    assert_eq!(moved.google_time_changed_at, None);
    assert_eq!(moved.google_needs_review_at, None);

    Ok(())
}

#[laravel::test]
async fn another_professionals_visit_is_not_found(app: Application) -> laravel::Result<()> {
    at_brasilia(&app)?;
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    let appointment = booked(&other, civil::date(2026, 9, 17), hour(14, 0)).await?;

    app.post(format!("/appointments/{}/moves", appointment.id))
        .acting_as(&user)
        .from("/agenda")
        .form(drop_on("2026-09-18", Some("15:15")))
        .await
        .assert_not_found();

    assert_untouched(&appointment).await
}

#[laravel::test]
async fn a_visit_of_an_archived_patient_is_refused(app: Application) -> laravel::Result<()> {
    at_brasilia(&app)?;
    let user = User::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;
    let appointment = create!(Appointment::factory().on(civil::date(2026, 9, 17), hour(14, 0)) {
        user: &user,
        patient: &archived,
    })
    .await?;

    app.post(format!("/appointments/{}/moves", appointment.id))
        .acting_as(&user)
        .from("/agenda")
        .form(drop_on("2026-09-18", Some("15:15")))
        .await
        .assert_invalid_messages(&[("appointment", REFUSED)]);

    assert_untouched(&appointment).await
}

#[laravel::test]
async fn a_visit_with_an_outcome_stays_where_it_happened(app: Application) -> laravel::Result<()> {
    at_brasilia(&app)?;
    let user = User::factory().create().await?;

    for outcome in AppointmentOutcome::ALL {
        let patient = create!(Patient::factory() { user: &user }).await?;
        let appointment = create!(Appointment::factory().on(civil::date(2026, 9, 17), hour(14, 0)) {
            user: &user,
            patient: &patient,
            outcome: outcome,
            outcome_at: laravel::now(),
        })
        .await?;

        app.post(format!("/appointments/{}/moves", appointment.id))
            .acting_as(&user)
            .from("/agenda")
            .form(drop_on("2026-09-18", Some("15:15")))
            .await
            .assert_invalid_messages(&[(
                "appointment",
                "Este atendimento já foi encerrado. Crie um novo agendamento.",
            )]);

        assert_untouched(&appointment).await?;
    }

    Ok(())
}

#[laravel::test]
async fn only_a_well_formed_slot_of_the_visible_week_takes_the_drop(app: Application) -> laravel::Result<()> {
    at_brasilia(&app)?;
    let user = User::factory().create().await?;
    let appointment = booked(&user, civil::date(2026, 9, 17), hour(14, 0)).await?;

    let refused = [
        ("2026-09-20", "15:15"),
        ("2026-09-12", "15:15"),
        ("2026-9-18", "15:15"),
        ("2026-02-30", "15:15"),
        ("2026-09-18", "14:10"),
        ("2026-09-18", "24:00"),
        ("2026-09-18", "9:15"),
    ];

    for (date, time) in refused {
        app.post(format!("/appointments/{}/moves", appointment.id))
            .acting_as(&user)
            .from("/agenda")
            .form(drop_on(date, Some(time)))
            .await
            .assert_invalid_messages(&[("appointment", REFUSED)]);
    }

    assert_untouched(&appointment).await?;

    app.post(format!("/appointments/{}/moves", appointment.id))
        .acting_as(&user)
        .from("/agenda")
        .form(vec![
            ("scheduled_on", "2026-09-22".to_owned()),
            ("starts_at", "08:45".to_owned()),
            ("offset", "1".to_owned()),
        ])
        .await
        .assert_redirect_back_without_errors();

    let moved = Appointment::find_or_fail(appointment.id).await?;

    assert_eq!(moved.scheduled_on, civil::date(2026, 9, 22));
    assert_eq!(moved.local_time()?.as_deref(), Some("08:45"));

    Ok(())
}

#[laravel::test]
async fn dropping_on_the_same_slot_changes_nothing(app: Application) -> laravel::Result<()> {
    at_brasilia(&app)?;
    let user = User::factory().create().await?;
    let appointment = booked(&user, civil::date(2026, 9, 17), hour(14, 0)).await?;

    app.post(format!("/appointments/{}/moves", appointment.id))
        .acting_as(&user)
        .from("/agenda")
        .form(drop_on("2026-09-17", Some("14:00")))
        .await
        .assert_redirect_back_without_errors();

    assert_untouched(&appointment).await
}

#[laravel::test]
async fn dropping_on_sem_horario_clears_the_time(app: Application) -> laravel::Result<()> {
    at_brasilia(&app)?;
    let user = User::factory().create().await?;
    let appointment = booked(&user, civil::date(2026, 9, 17), hour(14, 0)).await?;

    app.post(format!("/appointments/{}/moves", appointment.id))
        .acting_as(&user)
        .from("/agenda")
        .form(drop_on("2026-09-18", None))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Agendamento remarcado para 18/09, sem horário.");

    let moved = Appointment::find_or_fail(appointment.id).await?;

    assert_eq!(moved.scheduled_on, civil::date(2026, 9, 18));
    assert_eq!(moved.starts_at, None);
    assert_eq!(moved.previous_starts_at, appointment.starts_at);

    Ok(())
}

#[laravel::test]
async fn an_untimed_visit_dropped_on_the_grid_gets_a_time(app: Application) -> laravel::Result<()> {
    at_brasilia(&app)?;
    let user = User::factory().create().await?;
    let appointment = booked(&user, civil::date(2026, 9, 17), None).await?;

    app.post(format!("/appointments/{}/moves", appointment.id))
        .acting_as(&user)
        .from("/agenda")
        .form(drop_on("2026-09-15", Some("10:00")))
        .await
        .assert_redirect_back_without_errors();

    let moved = Appointment::find_or_fail(appointment.id).await?;

    assert_eq!(moved.starts_at, Some("2026-09-15T13:00:00Z".parse()?));

    Ok(())
}

#[laravel::test]
async fn a_day_drop_in_the_30_day_view_keeps_the_visits_own_time(app: Application) -> laravel::Result<()> {
    at_brasilia(&app)?;
    let user = User::factory().create().await?;
    let timed = booked(&user, civil::date(2026, 9, 17), hour(14, 0)).await?;
    let untimed = booked(&user, civil::date(2026, 9, 17), None).await?;

    for appointment in [&timed, &untimed] {
        app.post(format!("/appointments/{}/moves", appointment.id))
            .acting_as(&user)
            .from("/agenda")
            .form(drop_on_day("2026-10-01"))
            .await
            .assert_redirect_back_without_errors();
    }

    let timed = Appointment::find_or_fail(timed.id).await?;
    let untimed = Appointment::find_or_fail(untimed.id).await?;

    assert_eq!(timed.scheduled_on, civil::date(2026, 10, 1));
    assert_eq!(timed.starts_at, Some("2026-10-01T17:00:00Z".parse()?));
    assert_eq!(untimed.scheduled_on, civil::date(2026, 10, 1));
    assert_eq!(untimed.starts_at, None);

    Ok(())
}

#[laravel::test]
async fn the_30_day_view_takes_drops_only_inside_its_window(app: Application) -> laravel::Result<()> {
    at_brasilia(&app)?;
    let user = User::factory().create().await?;
    let appointment = booked(&user, civil::date(2026, 9, 17), hour(14, 0)).await?;

    for date in ["2026-09-13", "2026-10-16"] {
        app.post(format!("/appointments/{}/moves", appointment.id))
            .acting_as(&user)
            .from("/agenda")
            .form(drop_on_day(date))
            .await
            .assert_invalid_messages(&[("appointment", REFUSED)]);
    }

    assert_untouched(&appointment).await
}

#[laravel::test]
async fn the_agenda_marks_only_open_visits_as_draggable(app: Application) -> laravel::Result<()> {
    at_brasilia(&app)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    create!(Appointment::factory().on(WEDNESDAY, hour(9, 0)) { user: &user, patient: &patient }).await?;
    create!(Appointment::factory().on(WEDNESDAY, hour(10, 0)) {
        user: &user,
        patient: &patient,
        outcome: AppointmentOutcome::Faltou,
    })
    .await?;

    app.get("/agenda")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("weeks.0.3.entries.0.draggable", true)
        .equals("weeks.0.3.entries.1.draggable", false);

    Ok(())
}
