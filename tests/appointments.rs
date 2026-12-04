use app::models::{
    Appointment, AppointmentOrigin, AppointmentOutcome, AppointmentRemoval, AppointmentRemovalReason,
    AppointmentVisitType, Patient, Procedure, ProcedureCategory, User,
};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

#[laravel::test]
async fn a_new_appointment_is_a_timed_procedure_visit(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let appointment = Appointment::factory().recycle(&user).create().await?;
    let patient = Patient::find_or_fail(appointment.patient_id).await?;

    assert_eq!(appointment.user_id, user.id);
    assert_eq!(patient.user_id, Some(user.id));
    assert_eq!(appointment.duration_minutes, 60);
    assert_eq!(appointment.visit_type, AppointmentVisitType::Procedimento);
    assert_eq!(appointment.origin, AppointmentOrigin::Scheduled);
    assert!(!appointment.is_untimed());
    assert!(!appointment.is_cancelled());

    Ok(())
}

#[laravel::test]
async fn enums_are_stored_as_the_php_values(_app: Application) -> laravel::Result<()> {
    let appointment = create!(Appointment::factory().cancelled() {
        visit_type: AppointmentVisitType::Avaliacao,
        origin: AppointmentOrigin::AutoFromProcedure,
        category: ProcedureCategory::BotulinumToxin,
    })
    .await?;

    let row: (String, String, String, String) = db::table("appointments")
        .select(("visit_type", "origin", "category", "outcome"))
        .first()
        .await?
        .expect("row");

    assert_eq!(
        row,
        (
            "avaliacao".into(),
            "auto_from_procedure".into(),
            "toxina_botulinica".into(),
            "cancelado".into()
        )
    );

    let appointment = Appointment::find_or_fail(appointment.id).await?;
    assert!(appointment.is_cancelled());

    Ok(())
}

#[laravel::test]
async fn starts_at_is_the_brasilia_wall_clock_in_utc(_app: Application) -> laravel::Result<()> {
    let day = civil::date(2026, 9, 7);
    let appointment = Appointment::factory()
        .on(day, Some(civil::time(9, 30, 0, 0)))
        .create()
        .await?;

    assert_eq!(appointment.scheduled_on, day);
    assert_eq!(appointment.starts_at, Some("2026-09-07T12:30:00Z".parse()?));

    let untimed = Appointment::factory().on(day, None).create().await?;
    assert!(untimed.is_untimed());
    assert!(Appointment::factory().untimed().create().await?.is_untimed());

    Ok(())
}

#[laravel::test]
async fn the_planned_title_prefers_the_category(_app: Application) -> laravel::Result<()> {
    let retorno = create!(Appointment::factory() { visit_type: AppointmentVisitType::Retorno }).await?;
    let botox = create!(Appointment::factory() { category: ProcedureCategory::BotulinumToxin }).await?;

    assert_eq!(retorno.planned_title(), "Retorno");
    assert_eq!(botox.planned_title(), "Toxina Botulínica");

    Ok(())
}

#[laravel::test]
async fn labels_match_the_php_app(_app: Application) {
    let visits: Vec<_> = AppointmentVisitType::ALL.map(AppointmentVisitType::label).into();
    let outcomes: Vec<_> = AppointmentOutcome::ALL.map(AppointmentOutcome::label).into();

    assert_eq!(visits, ["Procedimento", "Avaliação", "Retorno"]);
    assert_eq!(outcomes, ["Compareceu", "Faltou", "Cancelado"]);
}

#[laravel::test]
async fn appointments_are_scoped_to_their_professional(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mine = Appointment::factory().recycle(&user).create().await?;
    Appointment::factory().create().await?;

    let found = Appointment::query().filter(Appointment::for_user(&user)).get().await?;

    assert_eq!(
        found.iter().map(|appointment| appointment.id).collect::<Vec<_>>(),
        [mine.id]
    );

    Ok(())
}

#[laravel::test]
async fn upcoming_skips_past_and_cancelled_visits(_app: Application) -> laravel::Result<()> {
    let today = civil::date(2026, 9, 7);
    Appointment::factory()
        .on(civil::date(2026, 9, 6), None)
        .create()
        .await?;
    Appointment::factory().on(today, None).cancelled().create().await?;
    let missed = create!(Appointment::factory().on(today, None) { outcome: AppointmentOutcome::Faltou }).await?;
    let ahead = Appointment::factory()
        .on(civil::date(2026, 9, 20), None)
        .create()
        .await?;

    let mut upcoming: Vec<_> = Appointment::query()
        .filter(Appointment::upcoming(today))
        .get()
        .await?
        .into_iter()
        .map(|appointment| appointment.id)
        .collect();
    upcoming.sort_unstable();

    assert_eq!(upcoming, [missed.id, ahead.id]);

    Ok(())
}

#[laravel::test]
async fn patients_with_a_visit_booked_drop_off_the_nudge_list(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let today = civil::date(2026, 9, 7);
    let booked = create!(Patient::factory() { user: &user }).await?;
    let cancelled = create!(Patient::factory() { user: &user }).await?;
    let waiting = create!(Patient::factory() { user: &user }).await?;

    Appointment::factory()
        .for_(Appointment::patient, &booked)
        .recycle(&user)
        .on(civil::date(2026, 9, 10), None)
        .create()
        .await?;
    Appointment::factory()
        .for_(Appointment::patient, &cancelled)
        .recycle(&user)
        .on(civil::date(2026, 9, 10), None)
        .cancelled()
        .create()
        .await?;
    Appointment::factory()
        .for_(Appointment::patient, &waiting)
        .recycle(&user)
        .on(civil::date(2026, 9, 1), None)
        .create()
        .await?;

    let mut nudge: Vec<_> = Patient::query()
        .filter(Patient::for_user(&user) & Patient::without_upcoming_appointment(&user, today))
        .get()
        .await?
        .into_iter()
        .map(|patient| patient.id)
        .collect();
    nudge.sort_unstable();

    assert_eq!(nudge, [cancelled.id, waiting.id]);

    Ok(())
}

#[laravel::test]
async fn an_appointment_keeps_its_procedure_and_lets_go_when_it_is_deleted(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let procedure = Procedure::factory().recycle(&user).create().await?;
    let appointment = create!(Appointment::factory() { procedure: &procedure })
        .recycle(&user)
        .await?;

    let loaded = Appointment::query()
        .filter(Appointment::id.eq(appointment.id))
        .with(Appointment::procedure)
        .first_or_fail()
        .await?;
    assert_eq!(
        loaded.procedure.as_ref().map(|procedure| procedure.id),
        Some(procedure.id)
    );

    procedure.delete().await?;

    assert_eq!(Appointment::find_or_fail(appointment.id).await?.procedure_id, None);

    Ok(())
}

#[laravel::test]
async fn a_removal_remembers_the_appointment_it_replaced(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let removal = AppointmentRemoval::factory().recycle(&user).create().await?;
    AppointmentRemoval::factory().create().await?;

    let found = AppointmentRemoval::query()
        .filter(AppointmentRemoval::for_user(&user))
        .get()
        .await?;

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, removal.id);
    assert_eq!(found[0].reason, AppointmentRemovalReason::DeletedInGoogle);
    assert!(
        found[0]
            .google_event_id
            .as_deref()
            .is_some_and(|id| id.starts_with("visocare1v"))
    );

    let reason: String = db::table("appointment_removals").value("reason").await?.expect("row");
    assert_eq!(reason, "deleted_in_google");

    Ok(())
}
