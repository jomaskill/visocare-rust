use app::models::{Appointment, AppointmentOutcome, AppointmentVisitType, Patient, Procedure, ProcedureCategory, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::Value;

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

fn day(value: &str) -> civil::Date {
    value.parse().expect("a valid date")
}

fn time(hour: i8, minute: i8) -> Option<civil::Time> {
    Some(civil::time(hour, minute, 0, 0))
}

/// Noon in São Paulo on Monday 21 September 2026.
async fn professional(app: &Application) -> laravel::Result<User> {
    app.travel_to(at("2026-09-21T15:00:00Z"));

    User::factory().create().await
}

async fn book(user: &User, name: &str, date: &str, starts: Option<civil::Time>) -> laravel::Result<Appointment> {
    let patient = create!(Patient::factory() { user: user, name: name }).await?;

    Appointment::factory()
        .for_(Appointment::patient, &patient)
        .recycle(user)
        .on(day(date), starts)
        .create()
        .await
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/inicio").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn an_empty_day_keeps_the_timeline_centred_on_now(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals("agenda.label", "Agenda de hoje")
        .equals("agenda.date", "2026-09-21")
        .equals("agenda.dateLabel", "21 de setembro 2026")
        .equals("agenda.weekdayLabel", "Segunda-feira")
        .equals("agenda.isToday", true)
        .equals("agenda.nowMinute", 720)
        .equals("agenda.nowLabel", "12:00")
        .equals("agenda.initialScrollMinute", 300)
        .has_count("agenda.timed", 0)
        .has_count("agenda.allDay", 0)
        .equals("nextDay", Value::Null);

    Ok(())
}

#[laravel::test]
async fn timed_visits_are_placed_by_minute_and_untimed_ones_go_to_the_all_day_lane(
    app: Application,
) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let mut morning = book(&user, "Paciente Manhã", "2026-09-21", time(9, 30)).await?;
    update!(morning {
        duration_minutes: 45_i16
    })
    .await?;
    book(&user, "Paciente Tarde", "2026-09-21", time(16, 0)).await?;
    book(&user, "Paciente Sem Hora", "2026-09-21", None).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("agenda.timed", 2)
        .first("agenda.timed", |entry| {
            entry
                .equals("top", 570)
                .equals("height", 45)
                .equals("column", 0)
                .equals("columns", 1)
                .equals("appointment.patientName", "Paciente Manhã")
                .equals("appointment.time", "09:30")
                .equals("appointment.durationMinutes", 45)
                .etc()
        })
        .equals("agenda.timed.1.top", 960)
        .equals("agenda.timed.1.height", 60)
        .has_count("agenda.allDay", 1)
        .equals("agenda.allDay.0.patientName", "Paciente Sem Hora")
        .equals("agenda.allDay.0.time", Value::Null);

    Ok(())
}

#[laravel::test]
async fn overlapping_visits_share_the_width_in_columns(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    book(&user, "Primeira", "2026-09-21", time(14, 0)).await?;
    book(&user, "Segunda", "2026-09-21", time(14, 30)).await?;
    book(&user, "Depois", "2026-09-21", time(17, 0)).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("agenda.timed.0.column", 0)
        .equals("agenda.timed.0.columns", 2)
        .equals("agenda.timed.1.column", 1)
        .equals("agenda.timed.1.columns", 2)
        .equals("agenda.timed.2.column", 0)
        .equals("agenda.timed.2.columns", 1);

    Ok(())
}

#[laravel::test]
async fn other_professionals_and_archived_patients_stay_off_the_agenda(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let mine = book(&user, "Paciente Minha", "2026-09-21", time(10, 0)).await?;
    book(
        &User::factory().create().await?,
        "Paciente Outro",
        "2026-09-21",
        time(10, 0),
    )
    .await?;
    book(
        &User::factory().create().await?,
        "Paciente Outro Amanhã",
        "2026-09-22",
        time(10, 0),
    )
    .await?;

    let archived = create!(Patient::factory().archived() { user: &user, name: "Paciente Arquivado" }).await?;
    for date in ["2026-09-21", "2026-09-22"] {
        Appointment::factory()
            .for_(Appointment::patient, &archived)
            .recycle(&user)
            .on(day(date), time(11, 0))
            .create()
            .await?;
    }

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("agenda.timed", 1)
        .equals("agenda.timed.0.appointment.id", mine.id)
        .equals("nextDay", Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_arrows_move_the_agenda_between_days(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    book(&user, "Paciente Ontem", "2026-09-20", time(9, 0)).await?;
    book(&user, "Paciente Hoje", "2026-09-21", time(10, 0)).await?;
    book(&user, "Paciente Futuro", "2026-09-22", time(16, 0)).await?;

    app.get("/inicio?dia=1")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("agenda.label", "Agenda do dia")
        .equals("agenda.offset", 1)
        .equals("agenda.date", "2026-09-22")
        .equals("agenda.dateLabel", "22 de setembro 2026")
        .equals("agenda.weekdayLabel", "Terça-feira")
        .equals("agenda.isToday", false)
        .equals("agenda.nowMinute", Value::Null)
        .equals("agenda.nowLabel", Value::Null)
        .equals("agenda.initialScrollMinute", 540)
        .has_count("agenda.timed", 1)
        .equals("agenda.timed.0.appointment.patientName", "Paciente Futuro");

    app.get("/inicio?dia=-1")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("agenda.dateLabel", "20 de setembro 2026")
        .equals("agenda.weekdayLabel", "Domingo")
        .equals("agenda.timed.0.appointment.patientName", "Paciente Ontem");

    app.get("/inicio?dia=abc")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("agenda.offset", 0)
        .equals("agenda.timed.0.appointment.patientName", "Paciente Hoje");

    Ok(())
}

#[laravel::test]
async fn the_day_turns_at_midnight_in_sao_paulo(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.travel_to(at("2026-09-17T01:30:00Z"));
    book(&user, "Paciente De Hoje", "2026-09-16", time(22, 0)).await?;
    book(&user, "Paciente De Amanha", "2026-09-17", time(9, 0)).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("agenda.dateLabel", "16 de setembro 2026")
        .equals("agenda.nowLabel", "22:30")
        .equals("agenda.timed.0.appointment.patientName", "Paciente De Hoje")
        .equals("nextDay.heading", "Amanhã, 17/09")
        .equals("nextDay.isTomorrow", true)
        .equals("nextDay.appointments.0.patientName", "Paciente De Amanha");

    Ok(())
}

#[laravel::test]
async fn open_visits_come_before_confirmed_and_called_off_ones(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let mut cancelled = book(&user, "Cancelada", "2026-09-21", time(8, 0)).await?;
    let mut confirmed = book(&user, "Confirmada", "2026-09-21", time(9, 0)).await?;
    book(&user, "Aberta Tarde", "2026-09-21", time(15, 0)).await?;
    book(&user, "Aberta Sem Hora", "2026-09-21", None).await?;

    update!(cancelled {
        outcome: AppointmentOutcome::Cancelado,
        outcome_at: laravel::now()
    })
    .await?;
    update!(confirmed {
        confirmed_at: laravel::now()
    })
    .await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("agenda.timed.0.appointment.patientName", "Aberta Tarde")
        .equals("agenda.timed.1.appointment.patientName", "Confirmada")
        .equals("agenda.timed.2.appointment.patientName", "Cancelada")
        .equals("agenda.timed.2.appointment.isMuted", true)
        .equals("agenda.allDay.0.patientName", "Aberta Sem Hora");

    Ok(())
}

#[laravel::test]
async fn friday_shows_monday_as_the_next_day(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.travel_to(at("2026-09-18T13:00:00Z"));

    let mut cancelled = book(&user, "Cancelada Sábado", "2026-09-19", time(10, 0)).await?;
    update!(cancelled {
        outcome: AppointmentOutcome::Cancelado,
        outcome_at: laravel::now()
    })
    .await?;

    let mut confirmed = book(&user, "Confirmada Manhã", "2026-09-21", time(9, 0)).await?;
    update!(confirmed {
        confirmed_at: laravel::now(),
        whatsapp_opened_at: at("2026-09-18T21:02:00Z")
    })
    .await?;
    book(&user, "Aberta Tarde", "2026-09-21", time(15, 0)).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("nextDay.heading", "Segunda, 21/09")
        .equals("nextDay.isTomorrow", false)
        .has_count("nextDay.appointments", 2)
        .equals("nextDay.appointments.0.patientName", "Aberta Tarde")
        .equals("nextDay.appointments.0.whatsappOpenedAt", Value::Null)
        .equals("nextDay.appointments.1.patientName", "Confirmada Manhã")
        .equals("nextDay.appointments.1.whatsappOpenedAt", "18:02")
        .equals("nextDay.appointments.1.state", "confirmed")
        .equals("nextDay.appointments.1.statusLabel", "Confirmado");

    Ok(())
}

#[laravel::test]
async fn a_card_carries_what_the_php_card_shows(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user, name: "Paciente Cartão" }).await?;
    let procedure = Procedure::factory()
        .for_(Procedure::patient, &patient)
        .recycle(&user)
        .create()
        .await?;

    create!(Appointment::factory().on(day("2026-09-21"), time(10, 0)) {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
        outcome: AppointmentOutcome::Compareceu,
        outcome_at: laravel::now(),
        procedure: &procedure,
        rescheduled_at: laravel::now(),
        previous_scheduled_on: day("2026-09-14"),
        previous_starts_at: at("2026-09-14T17:00:00Z"),
        google_time_changed_at: laravel::now(),
        google_needs_review_at: laravel::now(),
    })
    .recycle(&user)
    .await?;
    create!(Appointment::factory().on(day("2026-09-21"), time(11, 0)) {
        patient: &patient,
        visit_type: AppointmentVisitType::Avaliacao,
        outcome: AppointmentOutcome::Faltou,
        outcome_at: laravel::now(),
        google_needs_review_at: laravel::now(),
    })
    .recycle(&user)
    .await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .first("agenda.timed", |entry| {
            entry
                .scope("appointment", |card| {
                    card.equals("patientName", "Paciente Cartão")
                        .equals("title", "Toxina Botulínica")
                        .equals("state", "compareceu")
                        .equals("statusLabel", "Compareceu")
                        .equals("isMuted", false)
                        .equals("isCancelled", false)
                        .equals("needsReview", true)
                        .equals("timeChangedInGoogle", true)
                        .equals("rescheduledFrom", "14/09 às 14:00")
                        .equals(
                            "procedureUrl",
                            format!("/patients/{}/procedures/{}/edit", patient.id, procedure.id),
                        )
                        .etc()
                })
                .etc()
        })
        .scope("agenda.timed.1.appointment", |card| {
            card.equals("title", "Avaliação")
                .equals("state", "faltou")
                .equals("statusLabel", "Faltou")
                .equals("isMuted", true)
                .equals("needsReview", false)
                .equals("rescheduledFrom", Value::Null)
                .equals("procedureUrl", Value::Null)
                .etc()
        });

    Ok(())
}
