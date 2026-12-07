use app::models::{Appointment, Patient, Procedure, ProcedureCategory, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

const WEDNESDAY: civil::Date = civil::date(2026, 9, 16);

fn at_brasilia(app: &Application, date: civil::Date, hour: i8, minute: i8) -> laravel::Result<()> {
    app.travel_to(date.at(hour, minute, 0, 0).in_tz("America/Sao_Paulo")?);

    Ok(())
}

async fn appointment(
    user: &User,
    patient: &Patient,
    date: civil::Date,
    time: Option<civil::Time>,
    duration_minutes: i16,
) -> laravel::Result<Appointment> {
    create!(Appointment::factory().on(date, time) {
        user: user,
        patient: patient,
        duration_minutes: duration_minutes,
    })
    .await
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) {
    app.get("/agenda").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_agenda_opens_on_the_current_sunday_start_week(app: Application) -> laravel::Result<()> {
    at_brasilia(&app, WEDNESDAY, 10, 0)?;
    let user = User::factory().create().await?;

    app.get("/agenda")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("agenda/Index")
        .equals("view", "week")
        .equals("offset", 0)
        .equals("label", "13 – 19 set")
        .equals("isEmpty", true)
        .has_count("weeks", 1)
        .has_count("weeks.0", 7)
        .equals("weeks.0.0.date", "2026-09-13")
        .equals("weeks.0.0.dayLabel", "dom")
        .equals("weeks.0.0.isWeekend", true)
        .equals("weeks.0.3.isToday", true)
        .equals("weeks.0.4.heading", "Amanhã, 17/09")
        .equals("nowMinute", 600)
        .equals("initialScrollMinute", 420);

    Ok(())
}

#[laravel::test]
async fn the_view_and_offset_come_from_the_url(app: Application) -> laravel::Result<()> {
    at_brasilia(&app, WEDNESDAY, 10, 0)?;
    let user = User::factory().create().await?;

    app.get("/agenda?view=next_30_days")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("view", "next_30_days")
        .equals("label", "16 set – 15 out")
        .has_count("weeks", 5)
        .equals("weeks.0.2.inRange", false)
        .equals("weeks.0.3.inRange", true)
        .equals("nowMinute", serde_json::Value::Null);

    app.get("/agenda?offset=-2")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("label", "30 ago – 5 set")
        .equals("nowMinute", serde_json::Value::Null);

    app.get("/agenda?view=overdue&offset=1000")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("view", "week")
        .equals("offset", 52)
        .equals("weeks.0.0.date", "2027-09-12");

    Ok(())
}

#[laravel::test]
async fn timed_appointments_are_placed_on_the_grid(app: Application) -> laravel::Result<()> {
    at_brasilia(&app, WEDNESDAY, 10, 0)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Souza" }).await?;

    let first = appointment(&user, &patient, WEDNESDAY, Some(civil::time(14, 0, 0, 0)), 60).await?;
    let second = appointment(&user, &patient, WEDNESDAY, Some(civil::time(14, 30, 0, 0)), 60).await?;
    let untimed = appointment(&user, &patient, WEDNESDAY, None, 60).await?;

    app.get("/agenda")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("isEmpty", false)
        .has_count("weeks.0.3.entries", 3)
        .equals(
            "weeks.0.3.entries.0",
            json!({
                "type": "appointment",
                "id": untimed.id,
                "patientId": patient.id,
                "patientName": "Ana Souza",
                "time": null,
                "durationMinutes": 60,
                "placement": null,
                "draggable": true,
            }),
        )
        .equals("weeks.0.3.entries.1.id", first.id)
        .equals("weeks.0.3.entries.1.time", "14:00")
        .equals(
            "weeks.0.3.entries.1.placement",
            json!({ "top": 840, "height": 60, "column": 0, "columns": 2 }),
        )
        .equals("weeks.0.3.entries.2.id", second.id)
        .equals(
            "weeks.0.3.entries.2.placement",
            json!({ "top": 870, "height": 60, "column": 1, "columns": 2 }),
        );

    app.get("/agenda?view=next_30_days")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("weeks.0.3.entries.1.placement", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn only_the_professionals_active_patients_show(app: Application) -> laravel::Result<()> {
    at_brasilia(&app, WEDNESDAY, 10, 0)?;
    let user = User::factory().create().await?;
    let own = create!(Patient::factory() { user: &user, name: "Paciente da Agenda" }).await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;
    let other = User::factory().create().await?;
    let foreign = create!(Patient::factory() { user: &other, name: "Paciente de Outra Agenda" }).await?;

    appointment(&user, &own, WEDNESDAY, Some(civil::time(9, 0, 0, 0)), 60).await?;
    appointment(&user, &archived, WEDNESDAY, Some(civil::time(10, 0, 0, 0)), 60).await?;
    appointment(&other, &foreign, WEDNESDAY, Some(civil::time(11, 0, 0, 0)), 60).await?;
    appointment(&user, &own, civil::date(2026, 9, 21), None, 60).await?;

    for patient in [&own, &foreign] {
        create!(Procedure::factory() {
            patient: patient,
            category: ProcedureCategory::BotulinumToxin,
            procedure_date: civil::date(2026, 5, 17),
        })
        .await?;
    }

    app.get("/agenda")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("totalReturns", 1)
        .has_count("weeks.0.3.entries", 1)
        .equals("weeks.0.3.entries.0.patientName", "Paciente da Agenda")
        .has_count("weeks.0.4.entries", 1)
        .equals(
            "weeks.0.4.entries.0",
            json!({
                "type": "return",
                "patientId": own.id,
                "patientName": "Paciente da Agenda",
                "category": "toxina_botulinica",
                "categoryLabel": "Toxina Botulínica",
            }),
        )
        .has_count("weeks.0.6.entries", 0);

    Ok(())
}

#[laravel::test]
async fn late_at_night_today_is_the_brasilia_date(app: Application) -> laravel::Result<()> {
    let saturday = civil::date(2026, 9, 19);
    at_brasilia(&app, saturday, 23, 30)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    appointment(&user, &patient, saturday, Some(civil::time(23, 0, 0, 0)), 60).await?;

    app.get("/agenda")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("label", "13 – 19 set")
        .equals("today", "2026-09-19")
        .equals("weeks.0.6.isToday", true)
        .equals(
            "weeks.0.6.entries.0.placement",
            json!({ "top": 1380, "height": 60, "column": 0, "columns": 1 }),
        )
        .equals("nowMinute", 1410)
        .equals("initialScrollMinute", 600);

    Ok(())
}
