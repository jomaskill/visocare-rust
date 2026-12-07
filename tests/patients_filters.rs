use app::models::{
    Appointment, Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureCategory, TreatmentPlan, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::Value;

const TOXIN: ProcedureCategory = ProcedureCategory::BotulinumToxin;
const BIOSTIMULATOR: ProcedureCategory = ProcedureCategory::BioStimulator;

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

async fn treated(patient: &Patient, category: ProcedureCategory, on: &str) -> laravel::Result<Procedure> {
    create!(Procedure::factory() { patient: patient, category: category, procedure_date: day(on) }).await
}

async fn signed(patient: &Patient, kind: PatientAgreementType) -> laravel::Result<PatientAgreement> {
    create!(PatientAgreement::factory() { patient: patient, kind: kind, signed_at: at("2026-03-12T15:00:00Z") }).await
}

fn ids(rows: Vec<Value>) -> Vec<i64> {
    rows.iter().filter_map(|row| row["id"].as_i64()).collect()
}

#[laravel::test]
async fn pending_docs_lists_patients_missing_a_signed_document(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;

    let complete = patient(&user, "Paciente Completo").await?;
    signed(&complete, PatientAgreementType::Anamnese).await?;
    signed(&complete, PatientAgreementType::ImageAuthorization).await?;

    let half = patient(&user, "Paciente Metade").await?;
    signed(&half, PatientAgreementType::Anamnese).await?;

    app.get("/patients?filtro=pending_docs")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("filters.filter", "pending_docs")
        .has_count("patients.data", 1)
        .equals("patients.data.0.name", "Paciente Metade")
        .equals("patients.data.0.docsPending", true);

    app.get("/patients")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("patients.data.0.name", "Paciente Completo")
        .equals("patients.data.0.docsPending", false)
        .equals("patients.data.1.docsPending", true);

    Ok(())
}

#[laravel::test]
async fn active_plan_lists_patients_with_a_budget_and_counts_them(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;

    let with_plans = patient(&user, "Com Plano").await?;
    patient(&user, "Sem Plano").await?;

    for _ in 0..2 {
        create!(TreatmentPlan::factory() { patient: &with_plans, user: &user }).await?;
    }

    app.get("/patients?filtro=active_plan")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("patients.data", 1)
        .equals("patients.data.0.name", "Com Plano")
        .equals("patients.data.0.budgets", 2);

    Ok(())
}

#[laravel::test]
async fn recent_procedure_lists_patients_treated_in_the_last_30_days(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;

    let recent = patient(&user, "Recente").await?;
    treated(&recent, TOXIN, "2026-03-01").await?;
    treated(&recent, TOXIN, "2026-09-06").await?;
    treated(&patient(&user, "Antigo").await?, TOXIN, "2026-07-18").await?;
    treated(&patient(&user, "No Limite").await?, TOXIN, "2026-08-17").await?;

    app.get("/patients?filtro=recent_procedure")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("patients.data", 1)
        .equals("patients.data.0.name", "Recente")
        .equals("patients.data.0.lastProcedure", "6 set");

    Ok(())
}

#[laravel::test]
async fn no_recent_activity_lists_patients_untreated_for_90_days(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;

    treated(&patient(&user, "Ativo").await?, TOXIN, "2026-09-01").await?;
    treated(&patient(&user, "Inativo").await?, TOXIN, "2026-06-08").await?;
    patient(&user, "Nunca Tratado").await?;

    app.get("/patients?filtro=no_recent_activity")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("patients.data", 2)
        .equals("patients.data.0.name", "Inativo")
        .equals("patients.data.1.name", "Nunca Tratado")
        .equals("patients.data.1.lastProcedure", None::<String>);

    Ok(())
}

#[laravel::test]
async fn overdue_return_lists_only_unbooked_active_patients_past_a_return(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let other = User::factory().create().await?;

    treated(&patient(&user, "Vencido").await?, TOXIN, "2026-04-16").await?;
    treated(&patient(&user, "Em Dia").await?, TOXIN, "2026-08-16").await?;

    let superseded = patient(&user, "Superado").await?;
    treated(&superseded, TOXIN, "2026-04-16").await?;
    treated(&superseded, TOXIN, "2026-08-16").await?;

    let booked = patient(&user, "Com Retorno Marcado").await?;
    treated(&booked, TOXIN, "2026-04-16").await?;
    Appointment::factory()
        .for_(Appointment::patient, &booked)
        .recycle(&user)
        .on(day("2026-09-17"), None)
        .create()
        .await?;

    let cancelled = patient(&user, "Retorno Cancelado").await?;
    treated(&cancelled, TOXIN, "2026-04-16").await?;
    Appointment::factory()
        .for_(Appointment::patient, &cancelled)
        .recycle(&user)
        .on(day("2026-09-17"), None)
        .cancelled()
        .create()
        .await?;

    let archived = create!(Patient::factory().archived() { user: &user, name: "Arquivado" }).await?;
    treated(&archived, TOXIN, "2026-04-16").await?;
    treated(&patient(&other, "Alheio").await?, TOXIN, "2026-04-16").await?;

    app.get("/patients?filtro=overdue_return")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("filters.filter", "overdue_return")
        .has_count("patients.data", 2)
        .equals("patients.data.0.name", "Vencido")
        .equals("patients.data.1.name", "Retorno Cancelado");

    Ok(())
}

#[laravel::test]
async fn overdue_return_orders_the_most_overdue_first_across_pages(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    let mut tied = Vec::new();

    for index in 1..=20 {
        let patient = patient(&user, &format!("Empatado {index:02}")).await?;
        treated(&patient, TOXIN, "2026-04-01").await?;
        tied.push(patient.id);
    }

    let twice = patient(&user, "Duas Categorias").await?;
    treated(&twice, TOXIN, "2026-01-01").await?;
    treated(&twice, BIOSTIMULATOR, "2025-09-01").await?;

    let mut first_page = vec![twice.id];
    first_page.extend(&tied[..19]);

    app.get("/patients?filtro=overdue_return")
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("patients.data", |rows: Vec<Value>| ids(rows) == first_page);

    app.get("/patients?filtro=overdue_return&page=2")
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("patients.data", |rows: Vec<Value>| ids(rows) == [tied[19]]);

    Ok(())
}

#[laravel::test]
async fn nothing_is_overdue_when_no_return_has_passed(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;
    treated(&patient(&user, "Em Dia").await?, TOXIN, "2026-08-16").await?;

    app.get("/patients?filtro=overdue_return")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("patients.data", 0);

    Ok(())
}

#[laravel::test]
async fn the_return_badge_shows_the_days_overdue_or_the_next_return(app: Application) -> laravel::Result<()> {
    let user = professional(&app).await?;

    let late = patient(&user, "Atrasada").await?;
    treated(&late, TOXIN, "2026-05-06").await?;
    treated(&late, BIOSTIMULATOR, "2025-09-01").await?;

    treated(&patient(&user, "Bem Cuidada").await?, TOXIN, "2026-05-20").await?;
    patient(&user, "Sem Procedimento").await?;

    app.get("/patients")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("patients.data.0.name", "Atrasada")
        .equals("patients.data.0.returnBadge.overdue", true)
        .equals("patients.data.0.returnBadge.days", 15)
        .equals("patients.data.0.returnBadge.extra", 1)
        .equals("patients.data.0.lastProcedure", "6 mai")
        .equals("patients.data.1.name", "Bem Cuidada")
        .equals("patients.data.1.returnBadge.overdue", false)
        .equals("patients.data.1.returnBadge.label", "20 set")
        .equals("patients.data.1.returnBadge.extra", 0)
        .equals("patients.data.2.returnBadge", None::<Value>)
        .equals("patients.data.2.budgets", 0);

    Ok(())
}
