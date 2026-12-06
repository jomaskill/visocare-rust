use app::models::{
    Appointment, Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureCategory, TreatmentPlan,
    TreatmentPlanStatus, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};

const TOXIN: ProcedureCategory = ProcedureCategory::BotulinumToxin;

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

fn day(value: &str) -> civil::Date {
    value.parse().expect("a valid date")
}

/// Ten in the morning in São Paulo on Wednesday 16 September 2026.
async fn professional(app: &Application) -> laravel::Result<User> {
    app.travel_to(at("2026-09-16T13:00:00Z"));

    User::factory().create().await
}

async fn patient(user: &User, name: &str) -> laravel::Result<Patient> {
    create!(Patient::factory() { user: user, name: name }).await
}

async fn treated(patient: &Patient, on: &str) -> laravel::Result<Procedure> {
    create!(Procedure::factory() { patient: patient, category: TOXIN, procedure_date: day(on) }).await
}

async fn signed(patient: &Patient, kind: PatientAgreementType) -> laravel::Result<PatientAgreement> {
    create!(PatientAgreement::factory() { patient: patient, kind: kind, signed_at: at("2026-03-12T15:00:00Z") }).await
}

async fn plan(user: &User, status: TreatmentPlanStatus) -> laravel::Result<TreatmentPlan> {
    let patient = create!(Patient::factory() { user: user }).await?;

    create!(TreatmentPlan::factory() { patient: &patient, user: user, status: status }).await
}

#[laravel::test]
async fn a_new_professional_has_nothing_pending_and_no_opportunities(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals("today", "2026-09-16")
        .equals("pending.overdueReturns", 0)
        .equals("pending.unsignedDocuments", 0)
        .equals("pending.openBudgets", 0)
        .equals("opportunities.count", 0)
        .has_count("opportunities.items", 0);

    Ok(())
}

#[laravel::test]
async fn pending_counts_only_the_professionals_overdue_returns_documents_and_budgets(
    app: Application,
) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let other = User::factory().create().await?;

    let own = patient(&user, "Paciente Próprio").await?;
    treated(&own, "2026-04-17").await?;
    plan(&user, TreatmentPlanStatus::Draft).await?;

    let foreign = patient(&other, "Paciente Estrangeiro").await?;
    treated(&foreign, "2026-04-17").await?;
    plan(&other, TreatmentPlanStatus::Sent).await?;

    // The plan's own patient has no documents either.
    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("pending.overdueReturns", 1)
        .equals("pending.unsignedDocuments", 2)
        .equals("pending.openBudgets", 1);

    Ok(())
}

#[laravel::test]
async fn open_budgets_count_drafts_and_sent_plans_only(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;

    for status in TreatmentPlanStatus::ALL {
        plan(&user, status).await?;
    }

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("pending.openBudgets", 2);

    Ok(())
}

#[laravel::test]
async fn a_patient_booked_ahead_or_not_yet_due_is_not_overdue(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;

    let booked = patient(&user, "Paciente Agendado").await?;
    treated(&booked, "2026-04-17").await?;
    Appointment::factory()
        .for_(Appointment::patient, &booked)
        .recycle(&user)
        .on(day("2026-09-30"), None)
        .create()
        .await?;

    let future = patient(&user, "Paciente Futuro").await?;
    treated(&future, "2026-09-16").await?;

    let due_today = patient(&user, "Paciente Hoje").await?;
    treated(&due_today, "2026-05-16").await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("pending.overdueReturns", 1);

    Ok(())
}

#[laravel::test]
async fn documents_are_pending_until_both_current_versions_are_signed(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;

    let complete = patient(&user, "Paciente Completo").await?;
    signed(&complete, PatientAgreementType::Anamnese).await?;
    signed(&complete, PatientAgreementType::ImageAuthorization).await?;

    let half = patient(&user, "Paciente Metade").await?;
    signed(&half, PatientAgreementType::Anamnese).await?;

    let superseded = patient(&user, "Paciente Versão Antiga").await?;
    signed(&superseded, PatientAgreementType::ImageAuthorization).await?;
    create!(PatientAgreement::factory() {
        patient: &superseded,
        kind: PatientAgreementType::Anamnese,
        signed_at: at("2026-03-12T15:00:00Z"),
        superseded_at: at("2026-04-01T12:00:00Z"),
    })
    .await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("pending.unsignedDocuments", 2);

    Ok(())
}

#[laravel::test]
async fn opportunities_list_the_professionals_returns_in_the_next_30_days(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let other = User::factory().create().await?;

    treated(&patient(&user, "Paciente Oportunidade").await?, "2026-05-20").await?;
    treated(&patient(&user, "Paciente Limite").await?, "2026-06-15").await?;
    treated(&patient(&user, "Paciente Fora da Janela").await?, "2026-06-16").await?;
    treated(&patient(&user, "Paciente Já Atrasado").await?, "2026-05-15").await?;
    treated(&patient(&other, "Paciente Outra Profissional").await?, "2026-05-20").await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("opportunities.count", 2)
        .has_count("opportunities.items", 2)
        .equals("opportunities.items.0.patientName", "Paciente Oportunidade")
        .equals("opportunities.items.0.category", "toxina_botulinica")
        .equals("opportunities.items.0.categoryLabel", "Toxina Botulínica")
        .equals("opportunities.items.0.expectedReturn", "2026-09-20")
        .equals("opportunities.items.0.month", "set")
        .equals("opportunities.items.0.dayLabel", "20 de setembro")
        .equals("opportunities.items.1.patientName", "Paciente Limite")
        .equals("opportunities.items.1.expectedReturn", "2026-10-15")
        .equals("opportunities.items.1.month", "out");

    Ok(())
}

#[laravel::test]
async fn opportunities_show_the_soonest_four_and_count_the_rest(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;

    for (name, on) in [
        ("Paciente E", "2026-06-10"),
        ("Paciente A", "2026-05-17"),
        ("Paciente C", "2026-05-25"),
        ("Paciente B", "2026-05-20"),
        ("Paciente D", "2026-06-01"),
    ] {
        treated(&patient(&user, name).await?, on).await?;
    }

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("opportunities.count", 5)
        .has_count("opportunities.items", 4)
        .equals("opportunities.items.0.patientName", "Paciente A")
        .equals("opportunities.items.3.patientName", "Paciente D");

    Ok(())
}
