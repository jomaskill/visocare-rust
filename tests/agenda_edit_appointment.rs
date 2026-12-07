use app::models::{Appointment, AppointmentVisitType, Patient, ProcedureCategory, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

#[laravel::test]
async fn tapping_a_visit_fills_the_dialog_with_what_is_saved(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Beatriz Nunes" }).await?;
    let appointment = create!(Appointment::factory()
        .recycle(&user)
        .for_(Appointment::patient, &patient)
        .on(civil::date(2026, 9, 21), Some(civil::time(14, 30, 0, 0))) {
        duration_minutes: 45,
        visit_type: AppointmentVisitType::Retorno,
        category: ProcedureCategory::BotulinumToxin,
    })
    .await?;

    app.get(format!("/appointments/{}/edit", appointment.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!({
            "id": appointment.id,
            "patientName": "Beatriz Nunes",
            "scheduledOn": "2026-09-21",
            "startsAt": "14:30",
            "durationMinutes": 45,
            "visitType": "retorno",
            "category": "toxina_botulinica",
        }));

    Ok(())
}

#[laravel::test]
async fn an_untimed_visit_opens_without_a_time(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let appointment = create!(Appointment::factory()
        .recycle(&user)
        .on(civil::date(2026, 9, 21), None) {
        visit_type: AppointmentVisitType::Avaliacao,
        category: None::<ProcedureCategory>,
    })
    .await?;

    app.get(format!("/appointments/{}/edit", appointment.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("startsAt", json!(null))
        .assert_json_path("visitType", "avaliacao")
        .assert_json_path("category", json!(null));

    Ok(())
}

#[laravel::test]
async fn another_professionals_visit_cannot_be_opened(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let theirs = Appointment::factory().create().await?;

    app.get(format!("/appointments/{}/edit", theirs.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    app.get("/appointments/999999/edit")
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_open_a_visit(app: Application) -> laravel::Result<()> {
    let appointment = Appointment::factory().create().await?;

    app.get(format!("/appointments/{}/edit", appointment.id))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn saving_the_edit_returns_to_the_agenda(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let appointment = Appointment::factory()
        .recycle(&user)
        .on(civil::date(2026, 9, 21), Some(civil::time(14, 0, 0, 0)))
        .create()
        .await?;

    app.put(format!("/appointments/{}", appointment.id))
        .acting_as(&user)
        .from("/agenda?view=next_30_days")
        .form([
            ("scheduled_on", "2026-09-23"),
            ("starts_at", "10:00"),
            ("duration_minutes", "30"),
            ("visit_type", "procedimento"),
            ("category", "peel"),
        ])
        .await
        .assert_redirect_back_without_errors();

    let edited = Appointment::find_or_fail(appointment.id).await?;

    assert_eq!(edited.scheduled_on, civil::date(2026, 9, 23));
    assert_eq!(edited.local_time()?.as_deref(), Some("10:00"));
    assert_eq!(edited.category, Some(ProcedureCategory::Peel));
    assert_eq!(edited.previous_scheduled_on, Some(civil::date(2026, 9, 21)));

    Ok(())
}
