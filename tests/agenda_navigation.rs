use app::models::{Appointment, Patient, Procedure, ProcedureCategory, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

const WEDNESDAY: civil::Date = civil::date(2026, 9, 16);
const EMPTY: serde_json::Value = serde_json::Value::Null;

fn at_brasilia(app: &Application, date: civil::Date, hour: i8, minute: i8) -> laravel::Result<()> {
    app.travel_to(date.at(hour, minute, 0, 0).in_tz("America/Sao_Paulo")?);

    Ok(())
}

async fn visit(
    user: &User,
    patient: &Patient,
    date: civil::Date,
    time: Option<civil::Time>,
) -> laravel::Result<Appointment> {
    create!(Appointment::factory().on(date, time) { user: user, patient: patient }).await
}

/// A toxin applied on `on` comes due four months later.
async fn treated(patient: &Patient, on: civil::Date) -> laravel::Result<Procedure> {
    create!(Procedure::factory() {
        patient: patient,
        category: ProcedureCategory::BotulinumToxin,
        procedure_date: on,
    })
    .await
}

#[laravel::test]
async fn the_week_arrows_step_seven_days_and_hoje_returns(app: Application) -> laravel::Result<()> {
    at_brasilia(&app, WEDNESDAY, 10, 0)?;
    let user = User::factory().create().await?;

    for (offset, label, first_day) in [
        ("1", "20 – 26 set", "2026-09-20"),
        ("-1", "6 – 12 set", "2026-09-06"),
        ("0", "13 – 19 set", "2026-09-13"),
    ] {
        app.get(format!("/agenda?offset={offset}"))
            .acting_as(&user)
            .await
            .assert_inertia()
            .equals("label", label)
            .equals("weeks.0.0.date", first_day);
    }

    Ok(())
}

#[laravel::test]
async fn the_thirty_day_arrows_step_thirty_days(app: Application) -> laravel::Result<()> {
    at_brasilia(&app, WEDNESDAY, 10, 0)?;
    let user = User::factory().create().await?;

    app.get("/agenda?view=next_30_days&offset=1")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("offset", 1)
        .equals("label", "16 out – 14 nov");

    app.get("/agenda?view=next_30_days&offset=-500")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("offset", -12)
        .equals("weeks.0.0.date", "2025-09-21");

    Ok(())
}

#[laravel::test]
async fn a_return_shows_only_once_the_arrows_reach_its_week(app: Application) -> laravel::Result<()> {
    at_brasilia(&app, WEDNESDAY, 10, 0)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Rita Semana Seguinte" }).await?;
    treated(&patient, civil::date(2026, 5, 20)).await?;

    app.get("/agenda")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("totalReturns", 0)
        .equals("isEmpty", true);

    app.get("/agenda?offset=1")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("totalReturns", 1)
        .equals("isEmpty", false)
        .equals("weeks.0.0.entries.0.patientName", "Rita Semana Seguinte");

    Ok(())
}

#[laravel::test]
async fn the_day_detail_lists_every_visit_and_return_of_the_day(app: Application) -> laravel::Result<()> {
    at_brasilia(&app, civil::date(2026, 9, 14), 10, 0)?;
    let user = User::factory().create().await?;
    let helena = create!(Patient::factory() { user: &user, name: "Helena Duarte" }).await?;
    let igor = create!(Patient::factory() { user: &user, name: "Igor Nunes" }).await?;
    let thursday = civil::date(2026, 9, 17);

    let timed = visit(&user, &helena, thursday, Some(civil::time(14, 0, 0, 0))).await?;
    let untimed = visit(&user, &helena, thursday, None).await?;
    treated(&igor, civil::date(2026, 5, 17)).await?;

    app.get("/agenda?detalhe=2026-09-17")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("dayDetail.date", "2026-09-17")
        .equals("dayDetail.heading", "Quinta, 17/09")
        .has_count("dayDetail.appointments", 2)
        .equals("dayDetail.appointments.0.id", untimed.id)
        .equals("dayDetail.appointments.1.id", timed.id)
        .equals("dayDetail.appointments.1.patientName", "Helena Duarte")
        .equals("dayDetail.appointments.1.time", "14:00")
        .equals(
            "dayDetail.returns",
            json!([{
                "type": "return",
                "patientId": igor.id,
                "patientName": "Igor Nunes",
                "category": "toxina_botulinica",
                "categoryLabel": "Toxina Botulínica",
            }]),
        );

    app.get("/agenda")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("dayDetail", EMPTY);

    Ok(())
}

#[laravel::test]
async fn a_malformed_day_leaves_the_detail_closed(app: Application) -> laravel::Result<()> {
    at_brasilia(&app, WEDNESDAY, 10, 0)?;
    let user = User::factory().create().await?;

    for value in ["bogus", "2026-9-17", "2026-02-30", "2026-09-17T10:00"] {
        app.get(format!("/agenda?detalhe={value}"))
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("dayDetail", EMPTY);
    }

    Ok(())
}

#[laravel::test]
async fn day_detail_cards_carry_the_actions_of_their_day(app: Application) -> laravel::Result<()> {
    at_brasilia(&app, WEDNESDAY, 10, 0)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    visit(&user, &patient, WEDNESDAY, Some(civil::time(15, 0, 0, 0))).await?;
    let tomorrow = visit(&user, &patient, civil::date(2026, 9, 17), Some(civil::time(9, 0, 0, 0))).await?;

    app.get("/agenda?detalhe=2026-09-16")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("dayDetail.heading", "Quarta, 16/09")
        .equals(
            "dayDetail.appointments.0.pills",
            json!(["cancelar", "faltou", "compareceu"]),
        );

    app.get("/agenda?detalhe=2026-09-17")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("dayDetail.heading", "Amanhã, 17/09")
        .equals("dayDetail.appointments.0.pills", json!(["cancelar", "confirmar"]));

    app.post(format!("/appointments/{}/confirmation", tomorrow.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    app.get("/agenda?detalhe=2026-09-17")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("dayDetail.appointments.0.state", "confirmed")
        .equals("dayDetail.appointments.0.undo", "confirmation");

    Ok(())
}

#[laravel::test]
async fn the_day_detail_keeps_to_the_professionals_active_patients(app: Application) -> laravel::Result<()> {
    at_brasilia(&app, WEDNESDAY, 10, 0)?;
    let user = User::factory().create().await?;
    let own = create!(Patient::factory() { user: &user, name: "Paciente da Agenda" }).await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;
    let other = User::factory().create().await?;
    let foreign = create!(Patient::factory() { user: &other }).await?;
    let thursday = civil::date(2026, 9, 17);

    visit(&user, &own, thursday, Some(civil::time(9, 0, 0, 0))).await?;
    visit(&user, &archived, thursday, Some(civil::time(10, 0, 0, 0))).await?;
    visit(&other, &foreign, thursday, Some(civil::time(11, 0, 0, 0))).await?;
    treated(&foreign, civil::date(2026, 5, 17)).await?;

    app.get("/agenda?detalhe=2026-09-17")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("dayDetail.appointments", 1)
        .equals("dayDetail.appointments.0.patientName", "Paciente da Agenda")
        .has_count("dayDetail.returns", 0);

    Ok(())
}
