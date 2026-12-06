use app::actions::scheduling::link_procedure;
use app::models::{
    Appointment, AppointmentOrigin, AppointmentOutcome, AppointmentVisitType, Patient, Procedure, ProcedureCategory,
    User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::Value;

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

/// Noon in São Paulo on Monday 21 September 2026.
async fn professional(app: &Application) -> laravel::Result<User> {
    app.travel_to(at("2026-09-21T15:00:00Z"));

    User::factory().create().await
}

async fn procedure_for(user: &User, patient: &Patient) -> laravel::Result<Procedure> {
    Procedure::factory()
        .for_(Procedure::patient, patient)
        .recycle(user)
        .create()
        .await
}

fn form_url(patient: &Patient, appointment: &Appointment) -> String {
    format!("/patients/{}/appointments/{}/procedure", patient.id, appointment.id)
}

async fn appointments_of(procedure: &Procedure) -> laravel::Result<Vec<Appointment>> {
    Appointment::query()
        .filter(Appointment::procedure_id.eq(procedure.id))
        .get()
        .await
}

#[laravel::test]
async fn registering_a_procedure_from_an_appointment_links_it(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user, name: "Lívia Castro" }).await?;
    let appointment = create!(Appointment::factory().on(civil::date(2026, 9, 21), Some(civil::time(14, 0, 0, 0))) {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
    })
    .recycle(&user)
    .await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals(
            "agenda.timed.0.appointment.registerProcedureUrl",
            form_url(&patient, &appointment),
        )
        .equals("agenda.timed.0.appointment.procedureUrl", Value::Null);

    app.get(form_url(&patient, &appointment))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("procedures/Create")
        .equals("appointment.id", appointment.id)
        .equals("appointment.procedure_date", "2026-09-21")
        .equals("appointment.category", "toxina_botulinica");

    app.post(format!("/patients/{}/procedures", patient.id))
        .acting_as(&user)
        .form([
            ("title", ""),
            ("category", "toxina_botulinica"),
            ("procedure_date", "2026-09-21"),
            ("appointment_id", &appointment.id.to_string()),
        ])
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let procedure = Procedure::query()
        .filter(Procedure::patient_id.eq(patient.id))
        .first()
        .await?
        .expect("the procedure");
    let linked = Appointment::find_or_fail(appointment.id).await?;

    assert_eq!(procedure.title, "Toxina Botulínica");
    assert_eq!(linked.procedure_id, Some(procedure.id));
    assert_eq!(linked.outcome, Some(AppointmentOutcome::Compareceu));
    assert!(linked.outcome_at.is_some());
    assert_eq!(Appointment::query().count().await?, 1);

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals(
            "agenda.timed.0.appointment.procedureUrl",
            format!("/patients/{}/procedures/{}/edit", patient.id, procedure.id),
        )
        .equals("agenda.timed.0.appointment.registerProcedureUrl", Value::Null)
        .equals("agenda.timed.0.appointment.undo", Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_walk_in_procedure_gets_its_own_attended_visit(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(format!("/patients/{}/procedures", patient.id))
        .acting_as(&user)
        .form([
            ("title", "Preenchimento labial 1ml"),
            ("category", "lips_filling"),
            ("procedure_date", "2026-04-14"),
        ])
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let procedure = Procedure::query()
        .filter(Procedure::patient_id.eq(patient.id))
        .first()
        .await?
        .expect("the procedure");
    let mut appointments = appointments_of(&procedure).await?;

    assert_eq!(appointments.len(), 1);

    let appointment = appointments.remove(0);

    assert_eq!(appointment.user_id, user.id);
    assert_eq!(appointment.patient_id, patient.id);
    assert_eq!(appointment.scheduled_on, civil::date(2026, 4, 14));
    assert_eq!(appointment.starts_at, None);
    assert_eq!(appointment.duration_minutes, 60);
    assert_eq!(appointment.visit_type, AppointmentVisitType::Procedimento);
    assert_eq!(appointment.category, Some(ProcedureCategory::LipsFilling));
    assert_eq!(appointment.outcome, Some(AppointmentOutcome::Compareceu));
    assert!(appointment.outcome_at.is_some());
    assert_eq!(appointment.origin, AppointmentOrigin::AutoFromProcedure);
    assert!(appointment.google_sync_pending_at.is_some());

    Ok(())
}

#[laravel::test]
async fn linking_the_same_procedure_twice_keeps_one_visit(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = procedure_for(&user, &patient).await?;

    let first = link_procedure(&procedure, &patient, None, &user).await?;
    let second = link_procedure(&procedure, &patient, None, &user).await?;

    assert_eq!(second.id, first.id);
    assert_eq!(Appointment::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_visit_already_linked_elsewhere_is_left_alone(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let other = procedure_for(&user, &patient).await?;
    let appointment = create!(Appointment::factory() {
        patient: &patient,
        procedure: &other,
        outcome: AppointmentOutcome::Compareceu,
        outcome_at: laravel::now(),
    })
    .recycle(&user)
    .await?;
    let procedure = procedure_for(&user, &patient).await?;

    let linked = link_procedure(&procedure, &patient, Some(appointment.id), &user).await?;

    assert_ne!(linked.id, appointment.id);
    assert_eq!(linked.procedure_id, Some(procedure.id));
    assert_eq!(linked.origin, AppointmentOrigin::AutoFromProcedure);
    assert_eq!(
        Appointment::find_or_fail(appointment.id).await?.procedure_id,
        Some(other.id)
    );

    Ok(())
}

#[laravel::test]
async fn a_missed_visit_is_corrected_to_attended(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let appointment = create!(Appointment::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
        outcome: AppointmentOutcome::Faltou,
        outcome_at: laravel::now(),
    })
    .recycle(&user)
    .await?;

    app.post(format!("/patients/{}/procedures", patient.id))
        .acting_as(&user)
        .form([
            ("category", "toxina_botulinica"),
            ("procedure_date", "2026-09-21"),
            ("appointment_id", &appointment.id.to_string()),
        ])
        .await
        .assert_redirect();

    assert_eq!(
        Appointment::find_or_fail(appointment.id).await?.outcome,
        Some(AppointmentOutcome::Compareceu)
    );
    assert_eq!(Appointment::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn only_the_patients_professional_may_link(app: Application) -> laravel::Result<()> {
    let owner = professional(&app).await?;
    let stranger = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &owner }).await?;
    let procedure = procedure_for(&owner, &patient).await?;

    assert!(link_procedure(&procedure, &patient, None, &stranger).await.is_err());
    assert_eq!(Appointment::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_visit_that_already_holds_the_procedure_is_returned(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = procedure_for(&user, &patient).await?;
    let existing = create!(Appointment::factory() {
        patient: &patient,
        procedure: &procedure,
    })
    .recycle(&user)
    .await?;

    let linked = link_procedure(&procedure, &patient, None, &user).await?;

    assert_eq!(linked.id, existing.id);
    assert_eq!(appointments_of(&procedure).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_form_refuses_visits_it_cannot_link(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let other_patient = create!(Patient::factory() { user: &user }).await?;

    let stranger = User::factory().create().await?;
    let theirs = Appointment::factory().recycle(&stranger).create().await?;
    let mine = create!(Appointment::factory() { patient: &patient })
        .recycle(&user)
        .await?;
    let cancelled = create!(Appointment::factory().cancelled() { patient: &patient })
        .recycle(&user)
        .await?;

    app.get(format!("/patients/{}/appointments/{}/procedure", patient.id, theirs.id))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.get(form_url(&other_patient, &mine))
        .acting_as(&user)
        .await
        .assert_forbidden();
    app.get(form_url(&patient, &cancelled))
        .acting_as(&user)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_form_opens_the_procedure_a_visit_already_has(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = procedure_for(&user, &patient).await?;
    let appointment = create!(Appointment::factory() {
        patient: &patient,
        procedure: &procedure,
        outcome: AppointmentOutcome::Compareceu,
        outcome_at: laravel::now(),
    })
    .recycle(&user)
    .await?;

    app.get(form_url(&patient, &appointment))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/patients/{}/procedures/{}/edit", patient.id, procedure.id));

    Ok(())
}

#[laravel::test]
async fn a_visit_without_category_prefills_only_the_date(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let appointment = create!(Appointment::factory().on(civil::date(2026, 5, 10), None) {
        patient: &patient,
        visit_type: AppointmentVisitType::Avaliacao,
    })
    .recycle(&user)
    .await?;

    app.get(form_url(&patient, &appointment))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("appointment.procedure_date", "2026-05-10")
        .equals("appointment.category", Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_cancelled_card_offers_no_procedure_action(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    Appointment::factory().recycle(&user).cancelled().create().await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("agenda.timed.0.appointment.registerProcedureUrl", Value::Null)
        .equals("agenda.timed.0.appointment.procedureUrl", Value::Null);

    Ok(())
}
