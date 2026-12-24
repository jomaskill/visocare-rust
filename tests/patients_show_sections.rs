use app::models::{
    Appointment, AppointmentOutcome, Patient, PatientAgreement, PatientAgreementType, PhotoLabel, Procedure,
    ProcedureAgreement, ProcedureCategory, ProcedurePhoto, ProcedureReturn, TreatmentPlan, TreatmentPlanStatus, User,
};
use app::support::storage::PHOTOS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::{Value, json};

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

fn day(value: &str) -> civil::Date {
    value.parse().expect("a valid date")
}

fn time(hour: i8, minute: i8) -> Option<civil::Time> {
    Some(civil::time(hour, minute, 0, 0))
}

/// Ten in the morning in São Paulo on Wednesday 16 September 2026.
async fn professional(app: &Application) -> laravel::Result<User> {
    app.travel_to(at("2026-09-16T13:00:00Z"));

    User::factory().create().await
}

async fn patient_of(user: &User) -> laravel::Result<Patient> {
    create!(Patient::factory() { user: user, name: "Fernanda Lima" }).await
}

async fn book(user: &User, patient: &Patient, date: &str, starts: Option<civil::Time>) -> laravel::Result<Appointment> {
    create!(Appointment::factory().on(day(date), starts) { user: user, patient: patient }).await
}

async fn sign(patient: &Patient, kind: PatientAgreementType, signed_at: &str) -> laravel::Result<PatientAgreement> {
    create!(PatientAgreement::factory() { patient: patient, kind: kind, signed_at: at(signed_at) }).await
}

fn show(patient: &Patient) -> String {
    format!("/patients/{}", patient.id)
}

#[laravel::test]
async fn upcoming_appointments_come_soonest_first_with_untimed_visits_leading_their_day(
    app: Application,
) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = patient_of(&user).await?;

    book(&user, &patient, "2026-09-18", time(10, 0)).await?;
    book(&user, &patient, "2026-09-17", time(9, 0)).await?;
    book(&user, &patient, "2026-09-17", None).await?;
    book(&user, &patient, "2026-09-16", time(8, 0)).await?;

    app.get(show(&patient))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("upcomingAppointments", 4)
        .equals("upcomingAppointments.0.time", "08:00")
        .equals("upcomingAppointments.0.patientName", "Fernanda Lima")
        .equals(
            "upcomingAppointments.0.pills",
            json!(["cancelar", "faltou", "compareceu"]),
        )
        .equals("upcomingAppointments.1.time", Value::Null)
        .equals("upcomingAppointments.2.time", "09:00")
        .equals("upcomingAppointments.2.pills", json!(["cancelar", "confirmar"]))
        .equals("upcomingAppointments.3.time", "10:00");

    Ok(())
}

#[laravel::test]
async fn upcoming_appointments_leave_out_past_cancelled_and_other_professionals_visits(
    app: Application,
) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = patient_of(&user).await?;

    for hour in 9..=14 {
        book(&user, &patient, "2026-09-17", time(hour, 0)).await?;
    }

    book(&user, &patient, "2026-09-10", time(7, 0)).await?;
    create!(Appointment::factory().on(day("2026-09-18"), time(21, 0)).cancelled() {
        user: &user,
        patient: &patient,
    })
    .await?;
    let other = User::factory().create().await?;
    book(&other, &patient, "2026-09-17", time(20, 0)).await?;

    // All six go to the page, which shows five until "Ver tudo".
    app.get(show(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("upcomingAppointments", 6)
        .equals("upcomingAppointments.0.time", "09:00")
        .equals("upcomingAppointments.5.time", "14:00");

    Ok(())
}

#[laravel::test]
async fn a_patient_without_upcoming_visits_has_none_to_show(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = patient_of(&user).await?;

    app.get(show(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("upcomingAppointments", 0)
        .has_count("treatmentPlans", 0);

    Ok(())
}

#[laravel::test]
async fn the_patients_treatment_plans_are_listed_newest_first(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = patient_of(&user).await?;

    create!(TreatmentPlan::factory() {
        patient: &patient,
        user: &user,
        title: "Plano Primavera",
        total_price: 120_000,
        status: TreatmentPlanStatus::Draft,
        created_at: at("2026-07-10T13:00:00Z"),
    })
    .await?;
    create!(TreatmentPlan::factory() {
        patient: &patient,
        user: &user,
        title: "Plano Verão",
        total_price: 45_050,
        status: TreatmentPlanStatus::Sent,
        created_at: at("2026-09-14T13:00:00Z"),
    })
    .await?;
    create!(TreatmentPlan::factory() {
        patient: &patient,
        user: &user,
        title: "Plano Aprovado",
        status: TreatmentPlanStatus::Approved,
        created_at: at("2026-08-26T13:00:00Z"),
    })
    .await?;

    let other = User::factory().create().await?;
    create!(TreatmentPlan::factory() { user: &other, title: "Plano Alheio" })
        .recycle(&other)
        .await?;

    app.get(show(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("treatmentPlans", 3)
        .equals("treatmentPlans.0.title", "Plano Verão")
        .equals("treatmentPlans.0.total", "R$ 450,50")
        .equals("treatmentPlans.0.statusLabel", "Enviado")
        .equals("treatmentPlans.0.createdAgo", "há 2 dias")
        .equals("treatmentPlans.1.title", "Plano Aprovado")
        .equals("treatmentPlans.1.statusLabel", "Aprovado")
        .equals("treatmentPlans.1.createdAgo", "há 3 semanas")
        .equals("treatmentPlans.2.title", "Plano Primavera")
        .equals("treatmentPlans.2.total", "R$ 1.200,00")
        .equals("treatmentPlans.2.statusLabel", "Rascunho")
        .equals("treatmentPlans.2.createdAgo", "há 2 meses");

    Ok(())
}

#[laravel::test]
async fn a_new_patient_only_lacks_the_anamnese_and_image_authorization(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = patient_of(&user).await?;

    app.get(show(&patient)).acting_as(&user).await.assert_inertia().equals(
        "missingItems",
        json!([
            { "type": "anamnese", "label": "Anamnese pendente" },
            { "type": "image_auth", "label": "Autorização de imagem pendente" },
        ]),
    );

    Ok(())
}

#[laravel::test]
async fn the_latest_procedure_lists_every_gap_in_order(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = patient_of(&user).await?;
    create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
        procedure_date: day("2026-09-01"),
    })
    .await?;

    app.get(show(&patient)).acting_as(&user).await.assert_inertia().equals(
        "missingItems",
        json!([
            { "type": "photo_antes", "label": "Foto \"Antes\" no último procedimento" },
            { "type": "photo_depois", "label": "Foto \"Depois\" no último procedimento" },
            { "type": "unsigned_agreement", "label": "Termo de consentimento não assinado" },
            { "type": "no_return", "label": "Nenhum retorno registrado" },
            { "type": "anamnese", "label": "Anamnese pendente" },
            { "type": "image_auth", "label": "Autorização de imagem pendente" },
        ]),
    );

    Ok(())
}

#[laravel::test]
async fn a_complete_record_has_nothing_pending(app: Application) -> laravel::Result<()> {
    let _photos = storage::fake(PHOTOS)?;
    let user = professional(&app).await?;
    let patient = patient_of(&user).await?;

    // An older procedure missing everything does not count.
    create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
        procedure_date: day("2026-03-01"),
    })
    .await?;
    let latest = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
        procedure_date: day("2026-09-01"),
    })
    .await?;
    create!(ProcedurePhoto::factory() { procedure: &latest, label: PhotoLabel::Before }).await?;
    create!(ProcedurePhoto::factory() { procedure: &latest, label: PhotoLabel::After }).await?;
    create!(ProcedureAgreement::factory() { procedure: &latest, signed_at: at("2026-09-01T13:00:00Z") }).await?;
    create!(ProcedureReturn::factory() { procedure: &latest, return_date: day("2026-09-20") }).await?;
    sign(&patient, PatientAgreementType::Anamnese, "2026-09-01T13:00:00Z").await?;
    sign(
        &patient,
        PatientAgreementType::ImageAuthorization,
        "2026-09-01T13:00:00Z",
    )
    .await?;

    app.get(show(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("missingItems", 0);

    Ok(())
}

#[laravel::test]
async fn each_gap_clears_on_its_own(app: Application) -> laravel::Result<()> {
    let _photos = storage::fake(PHOTOS)?;
    let user = professional(&app).await?;
    let patient = patient_of(&user).await?;
    let latest = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::Other,
        procedure_date: day("2026-09-01"),
    })
    .await?;
    create!(ProcedurePhoto::factory() { procedure: &latest, label: PhotoLabel::After }).await?;
    sign(
        &patient,
        PatientAgreementType::ImageAuthorization,
        "2026-09-01T13:00:00Z",
    )
    .await?;
    // An unsigned anamnese is still pending.
    create!(PatientAgreement::factory() { patient: &patient, kind: PatientAgreementType::Anamnese }).await?;

    // "Outro" has no consent term to sign.
    app.get(show(&patient)).acting_as(&user).await.assert_inertia().equals(
        "missingItems",
        json!([
            { "type": "photo_antes", "label": "Foto \"Antes\" no último procedimento" },
            { "type": "no_return", "label": "Nenhum retorno registrado" },
            { "type": "anamnese", "label": "Anamnese pendente" },
        ]),
    );

    Ok(())
}

#[laravel::test]
async fn an_unsigned_consent_term_is_still_pending(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = patient_of(&user).await?;
    let latest = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::LipsFilling,
        procedure_date: day("2026-09-01"),
    })
    .await?;
    create!(ProcedureAgreement::factory() { procedure: &latest }).await?;

    app.get(show(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("missingItems.2.type", "unsigned_agreement");

    Ok(())
}

#[laravel::test]
async fn the_retention_line_runs_from_the_most_recent_signature(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = patient_of(&user).await?;

    app.get(show(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("retentionEndsAt", Value::Null);

    sign(&patient, PatientAgreementType::Anamnese, "2020-01-10T15:00:00Z").await?;
    sign(
        &patient,
        PatientAgreementType::ContratoPrestacaoServicos,
        "2024-06-01T15:00:00Z",
    )
    .await?;

    app.get(show(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("retentionEndsAt", "10/01/2040");

    Ok(())
}

#[laravel::test]
async fn a_signed_consent_term_keeps_the_record_for_twenty_years(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = patient_of(&user).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    create!(ProcedureAgreement::factory() { procedure: &procedure, signed_at: at("2025-03-12T15:00:00Z") }).await?;

    app.get(show(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("retentionEndsAt", "12/03/2045");

    Ok(())
}

#[laravel::test]
async fn another_professionals_patient_reveals_nothing(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let other = User::factory().create().await?;
    let theirs = patient_of(&other).await?;
    book(&other, &theirs, "2026-09-17", time(9, 0)).await?;
    create!(TreatmentPlan::factory() { patient: &theirs, user: &other }).await?;

    app.get(show(&theirs)).acting_as(&user).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_no_show_earlier_today_still_lists_muted_with_its_undo(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let patient = patient_of(&user).await?;
    create!(Appointment::factory().on(day("2026-09-16"), time(8, 0)) {
        user: &user,
        patient: &patient,
        outcome: AppointmentOutcome::Faltou,
        outcome_at: laravel::now(),
    })
    .await?;

    app.get(show(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("upcomingAppointments", 1)
        .equals("upcomingAppointments.0.state", "faltou")
        .equals("upcomingAppointments.0.isMuted", true)
        .equals("upcomingAppointments.0.undo", "outcome");

    Ok(())
}
