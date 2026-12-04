use app::models::{Appointment, AppointmentOutcome, Patient, Procedure, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::{Value, json};

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

/// Noon in São Paulo on Monday 21 September 2026.
async fn professional(app: &Application) -> laravel::Result<User> {
    app.travel_to(at("2026-09-21T15:00:00Z"));

    User::factory().create().await
}

async fn book(user: &User, date: civil::Date) -> laravel::Result<Appointment> {
    Appointment::factory()
        .recycle(user)
        .on(date, Some(civil::time(10, 0, 0, 0)))
        .create()
        .await
}

fn today() -> civil::Date {
    civil::date(2026, 9, 21)
}

fn tomorrow() -> civil::Date {
    civil::date(2026, 9, 22)
}

async fn fresh(appointment: &Appointment) -> laravel::Result<Appointment> {
    Appointment::find_or_fail(appointment.id).await
}

#[laravel::test]
async fn confirming_keeps_the_first_confirmation_time(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let appointment = book(&user, tomorrow()).await?;
    let url = format!("/appointments/{}/confirmation", appointment.id);

    app.post(&url)
        .acting_as(&user)
        .from("/inicio")
        .await
        .assert_redirect_to("/inicio");

    let confirmed_at = fresh(&appointment).await?.confirmed_at;
    assert_eq!(confirmed_at, Some(at("2026-09-21T15:00:00Z")));

    app.travel_to(at("2026-09-21T15:10:00Z"));
    app.post(&url).acting_as(&user).await.assert_redirect();

    assert_eq!(fresh(&appointment).await?.confirmed_at, confirmed_at);

    app.delete(&url).acting_as(&user).await.assert_redirect();

    assert_eq!(fresh(&appointment).await?.confirmed_at, None);

    Ok(())
}

#[laravel::test]
async fn a_closed_visit_cannot_be_confirmed_or_unconfirmed(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let cancelled = Appointment::factory().recycle(&user).cancelled().create().await?;
    let missed = create!(Appointment::factory().recycle(&user) {
        outcome: AppointmentOutcome::Faltou,
        outcome_at: laravel::now(),
        confirmed_at: at("2026-09-20T12:00:00Z"),
    })
    .await?;

    app.post(format!("/appointments/{}/confirmation", cancelled.id))
        .acting_as(&user)
        .await
        .assert_invalid_messages(&[("appointment", "Este atendimento já tem um desfecho registrado.")]);
    app.delete(format!("/appointments/{}/confirmation", missed.id))
        .acting_as(&user)
        .await
        .assert_invalid_messages(&[("appointment", "Este atendimento já tem um desfecho registrado.")]);

    assert_eq!(fresh(&cancelled).await?.confirmed_at, None);
    assert_eq!(fresh(&missed).await?.confirmed_at, Some(at("2026-09-20T12:00:00Z")));

    Ok(())
}

#[laravel::test]
async fn a_no_show_keeps_the_confirmation_and_records_when(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let appointment = create!(Appointment::factory().recycle(&user) {
        confirmed_at: at("2026-09-20T12:00:00Z"),
    })
    .await?;

    app.post(format!("/appointments/{}/outcome", appointment.id))
        .acting_as(&user)
        .form([("outcome", "faltou")])
        .await
        .assert_redirect()
        .assert_valid(&["appointment", "outcome"]);

    let missed = fresh(&appointment).await?;

    assert_eq!(missed.outcome, Some(AppointmentOutcome::Faltou));
    assert_eq!(missed.outcome_at, Some(at("2026-09-21T15:00:00Z")));
    assert_eq!(missed.confirmed_at, Some(at("2026-09-20T12:00:00Z")));
    assert_eq!(missed.google_sync_pending_at, None);

    Ok(())
}

#[laravel::test]
async fn attendance_and_no_shows_wait_for_the_visit_day(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let ahead = book(&user, tomorrow()).await?;
    let earlier_today = book(&user, today()).await?;

    for outcome in ["compareceu", "faltou"] {
        app.post(format!("/appointments/{}/outcome", ahead.id))
            .acting_as(&user)
            .form([("outcome", outcome)])
            .await
            .assert_invalid_messages(&[("appointment", "Este agendamento ainda não aconteceu.")]);
    }

    assert_eq!(fresh(&ahead).await?.outcome, None);

    app.post(format!("/appointments/{}/outcome", earlier_today.id))
        .acting_as(&user)
        .form([("outcome", "compareceu")])
        .await
        .assert_valid(&["appointment"]);

    assert_eq!(
        fresh(&earlier_today).await?.outcome,
        Some(AppointmentOutcome::Compareceu)
    );

    Ok(())
}

#[laravel::test]
async fn cancelling_a_future_visit_flags_it_for_google(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let appointment = book(&user, tomorrow()).await?;

    app.post(format!("/appointments/{}/outcome", appointment.id))
        .acting_as(&user)
        .form([("outcome", "cancelado")])
        .await
        .assert_valid(&["appointment"]);

    let cancelled = fresh(&appointment).await?;

    assert_eq!(cancelled.outcome, Some(AppointmentOutcome::Cancelado));
    assert_eq!(cancelled.outcome_at, Some(at("2026-09-21T15:00:00Z")));
    assert_eq!(cancelled.google_sync_pending_at, Some(at("2026-09-21T15:00:00Z")));

    Ok(())
}

#[laravel::test]
async fn a_recorded_outcome_is_never_overwritten(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let missed = create!(Appointment::factory().recycle(&user) {
        outcome: AppointmentOutcome::Faltou,
        outcome_at: laravel::now(),
    })
    .await?;
    let cancelled = Appointment::factory().recycle(&user).cancelled().create().await?;

    for appointment in [&missed, &cancelled] {
        app.post(format!("/appointments/{}/outcome", appointment.id))
            .acting_as(&user)
            .form([("outcome", "compareceu")])
            .await
            .assert_invalid_messages(&[("appointment", "Este atendimento já tem um desfecho registrado.")]);
    }

    assert_eq!(fresh(&missed).await?.outcome, Some(AppointmentOutcome::Faltou));
    assert_eq!(fresh(&cancelled).await?.outcome, Some(AppointmentOutcome::Cancelado));

    Ok(())
}

#[laravel::test]
async fn the_outcome_must_be_one_of_the_list(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let appointment = book(&user, today()).await?;

    app.post(format!("/appointments/{}/outcome", appointment.id))
        .acting_as(&user)
        .form([("outcome", "remarcado")])
        .await
        .assert_invalid_messages(&[("outcome", "Escolha um desfecho da lista.")]);

    assert_eq!(fresh(&appointment).await?.outcome, None);

    Ok(())
}

#[laravel::test]
async fn undoing_an_outcome_reopens_the_visit(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let missed = create!(Appointment::factory().recycle(&user) {
        outcome: AppointmentOutcome::Faltou,
        outcome_at: laravel::now(),
    })
    .await?;
    let cancelled = Appointment::factory().recycle(&user).cancelled().create().await?;

    for appointment in [&missed, &cancelled] {
        app.delete(format!("/appointments/{}/outcome", appointment.id))
            .acting_as(&user)
            .await
            .assert_valid(&["appointment"]);
    }

    let reopened = fresh(&missed).await?;
    assert_eq!(reopened.outcome, None);
    assert_eq!(reopened.outcome_at, None);
    assert_eq!(reopened.google_sync_pending_at, None);

    let restored = fresh(&cancelled).await?;
    assert_eq!(restored.outcome, None);
    assert_eq!(restored.outcome_at, None);
    assert_eq!(restored.google_sync_pending_at, Some(at("2026-09-21T15:00:00Z")));

    Ok(())
}

#[laravel::test]
async fn an_attendance_with_its_procedure_cannot_be_undone(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = Procedure::factory()
        .for_(Procedure::patient, &patient)
        .recycle(&user)
        .create()
        .await?;
    let attended = create!(Appointment::factory().recycle(&user) {
        patient: &patient,
        outcome: AppointmentOutcome::Compareceu,
        outcome_at: laravel::now(),
        procedure: &procedure,
    })
    .await?;

    app.delete(format!("/appointments/{}/outcome", attended.id))
        .acting_as(&user)
        .await
        .assert_invalid_messages(&[(
            "appointment",
            "Este atendimento tem um procedimento registrado e não pode ser desfeito.",
        )]);

    assert_eq!(fresh(&attended).await?.outcome, Some(AppointmentOutcome::Compareceu));

    Ok(())
}

#[laravel::test]
async fn only_the_professionals_visits_of_active_patients_can_be_changed(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let theirs = book(&User::factory().create().await?, today()).await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;
    let of_archived = create!(Appointment::factory().recycle(&user) { patient: &archived }).await?;

    for appointment in [&theirs, &of_archived] {
        let base = format!("/appointments/{}", appointment.id);

        app.post(format!("{base}/confirmation"))
            .acting_as(&user)
            .await
            .assert_not_found();
        app.delete(format!("{base}/confirmation"))
            .acting_as(&user)
            .await
            .assert_not_found();
        app.post(format!("{base}/outcome"))
            .acting_as(&user)
            .form([("outcome", "cancelado")])
            .await
            .assert_not_found();
        app.delete(format!("{base}/outcome"))
            .acting_as(&user)
            .await
            .assert_not_found();

        let untouched = fresh(appointment).await?;
        assert_eq!(untouched.confirmed_at, None);
        assert_eq!(untouched.outcome, None);
    }

    app.post(format!("/appointments/{}/confirmation", theirs.id))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn the_cards_offer_the_actions_of_their_day_and_state(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = Procedure::factory()
        .for_(Procedure::patient, &patient)
        .recycle(&user)
        .create()
        .await?;

    book(&user, today()).await?;
    create!(Appointment::factory().on(today(), Some(civil::time(11, 0, 0, 0))) {
        confirmed_at: laravel::now(),
    })
    .recycle(&user)
    .await?;
    create!(Appointment::factory().on(today(), Some(civil::time(12, 0, 0, 0))) {
        patient: &patient,
        outcome: AppointmentOutcome::Compareceu,
        outcome_at: laravel::now(),
        procedure: &procedure,
    })
    .recycle(&user)
    .await?;
    create!(Appointment::factory().on(today(), Some(civil::time(13, 0, 0, 0))) {
        outcome: AppointmentOutcome::Faltou,
        outcome_at: laravel::now(),
    })
    .recycle(&user)
    .await?;
    book(&user, tomorrow()).await?;
    create!(Appointment::factory().on(tomorrow(), Some(civil::time(11, 0, 0, 0))) {
        confirmed_at: laravel::now(),
    })
    .recycle(&user)
    .await?;

    let card = |state: &str, undo: Value, pills: Value| json!({ "state": state, "undo": undo, "pills": pills });

    let response = app.get("/inicio").acting_as(&user).await;
    let props = response.assert_inertia();
    let cards = |path: &str| -> Vec<Value> {
        props
            .prop(path)
            .and_then(Value::as_array)
            .expect("a list of cards")
            .iter()
            .map(|entry| {
                let card = entry.get("appointment").unwrap_or(entry);
                json!({ "state": card["state"], "undo": card["undo"], "pills": card["pills"] })
            })
            .collect()
    };

    assert_eq!(
        cards("agenda.timed"),
        [
            card("unconfirmed", Value::Null, json!(["cancelar", "faltou", "compareceu"])),
            card(
                "confirmed",
                json!("confirmation"),
                json!(["cancelar", "faltou", "compareceu"])
            ),
            card("compareceu", Value::Null, json!([])),
            card("faltou", json!("outcome"), json!([])),
        ]
    );
    assert_eq!(
        cards("nextDay.appointments"),
        [
            card("unconfirmed", Value::Null, json!(["cancelar", "confirmar"])),
            card("confirmed", json!("confirmation"), json!([])),
        ]
    );

    Ok(())
}
