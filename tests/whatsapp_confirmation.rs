use app::models::{Appointment, Patient, User};
use app::support::whatsapp;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::Value;

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

async fn book(user: &User, phone: &str, date: civil::Date) -> laravel::Result<Appointment> {
    let patient = create!(Patient::factory() { user: user, name: "Marina Lopes", phone: phone }).await?;

    Appointment::factory()
        .for_(Appointment::patient, &patient)
        .recycle(user)
        .on(date, Some(civil::time(14, 0, 0, 0)))
        .create()
        .await
}

async fn fresh(appointment: &Appointment) -> laravel::Result<Appointment> {
    Appointment::find_or_fail(appointment.id).await
}

#[laravel::test]
async fn friday_opens_a_neutral_message_for_monday(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-09-18T13:00:00Z"));
    let user = User::factory().create().await?;
    let appointment = book(&user, "(31) 99876-5432", civil::date(2026, 9, 21)).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("nextDay.heading", "Segunda, 21/09")
        .equals(
            "nextDay.appointments.0.whatsappUrl",
            whatsapp::url(
                "31998765432",
                "Olá! Passando para confirmar seu horário na segunda, 21/09, às 14:00. Podemos confirmar?",
            ),
        )
        .equals("nextDay.appointments.0.whatsappOpenedAt", Value::Null);

    app.travel_to(at("2026-09-18T21:02:00Z"));

    app.post(format!("/appointments/{}/whatsapp-opening", appointment.id))
        .acting_as(&user)
        .from("/inicio")
        .await
        .assert_redirect_to("/inicio");

    let opened = fresh(&appointment).await?;
    assert_eq!(opened.whatsapp_opened_at, Some(at("2026-09-18T21:02:00Z")));
    assert_eq!(opened.confirmed_at, None);

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("nextDay.appointments.0.whatsappOpenedAt", "18:02")
        .equals("nextDay.appointments.0.state", "unconfirmed");

    Ok(())
}

#[laravel::test]
async fn tomorrow_is_named_amanha_in_the_message(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-09-17T13:00:00Z"));
    let user = User::factory().create().await?;
    book(&user, "+55 31 3333-0001", civil::date(2026, 9, 18)).await?;

    app.get("/inicio").acting_as(&user).await.assert_inertia().equals(
        "nextDay.appointments.0.whatsappUrl",
        whatsapp::url(
            "3133330001",
            "Olá! Passando para confirmar seu horário amanhã, 18/09, às 14:00. Podemos confirmar?",
        ),
    );

    Ok(())
}

#[laravel::test]
async fn a_phone_that_cannot_be_dialled_gets_no_link(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-09-17T13:00:00Z"));
    let user = User::factory().create().await?;
    book(&user, "99999-0001", civil::date(2026, 9, 18)).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("nextDay.appointments.0.whatsappUrl", Value::Null);

    Ok(())
}

#[laravel::test]
async fn only_the_owner_can_record_an_opening(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-09-17T13:00:00Z"));
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let appointment = book(&owner, "(31) 99876-5432", civil::date(2026, 9, 18)).await?;

    app.post(format!("/appointments/{}/whatsapp-opening", appointment.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    assert_eq!(fresh(&appointment).await?.whatsapp_opened_at, None);

    Ok(())
}
