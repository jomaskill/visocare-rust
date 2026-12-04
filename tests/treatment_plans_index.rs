use app::models::{Patient, TreatmentPlan, TreatmentPlanStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

#[laravel::test]
async fn guests_cannot_list_treatment_plans(app: Application) {
    app.get("/treatment-plans").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn a_professional_sees_only_their_plans_newest_first(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Costa" }).await?;
    create!(TreatmentPlan::factory() { patient: &patient, user: &user, title: "Plano Antigo", created_at: at("2026-11-01T12:00:00Z") })
        .await?;
    create!(TreatmentPlan::factory() { patient: &patient, user: &user, title: "Plano Novo", created_at: at("2026-12-01T12:00:00Z") })
        .await?;
    create!(TreatmentPlan::factory() { title: "Plano de Outra Clínica" }).await?;

    app.get("/treatment-plans")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("treatment-plans/Index")
        .has_count("plans.data", 2)
        .equals("plans.data.0.title", "Plano Novo")
        .equals("plans.data.1.title", "Plano Antigo")
        .equals("hasPatients", true);

    Ok(())
}

#[laravel::test]
async fn each_row_shows_patient_total_status_date_and_whatsapp_message(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Costa" }).await?;
    create!(TreatmentPlan::factory() {
        patient: &patient,
        user: &user,
        title: "Plano Facial",
        total_price: 240_000,
        status: TreatmentPlanStatus::Sent,
        created_at: at("2026-12-02T01:30:00Z"),
    })
    .await?;

    app.get("/treatment-plans")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("plans.data.0.patientName", "Ana Costa")
        .equals("plans.data.0.total", "R$ 2.400,00")
        .equals("plans.data.0.status", "sent")
        .equals("plans.data.0.statusLabel", "Enviado")
        .equals("plans.data.0.createdOn", "01/12/2026")
        .equals(
            "plans.data.0.whatsappMessage",
            "Olá Ana Costa! Preparei um orçamento personalizado para você: *Plano Facial* no valor de *R$ 2.400,00*. Gostaria de conversar sobre o plano de tratamento? 😊",
        );

    Ok(())
}

#[laravel::test]
async fn the_search_matches_patient_name_or_title(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let ana = create!(Patient::factory() { user: &user, name: "Ana Costa" }).await?;
    let bruna = create!(Patient::factory() { user: &user, name: "Bruna Lima" }).await?;
    create!(TreatmentPlan::factory() { patient: &ana, user: &user, title: "Harmonização" }).await?;
    create!(TreatmentPlan::factory() { patient: &bruna, user: &user, title: "Rejuvenescimento" }).await?;

    for (term, expected) in [("costa", "Harmonização"), ("rejuven", "Rejuvenescimento")] {
        app.get(format!("/treatment-plans?busca={term}"))
            .acting_as(&user)
            .await
            .assert_inertia()
            .has_count("plans.data", 1)
            .equals("plans.data.0.title", expected)
            .equals("filters.search", term);
    }

    Ok(())
}

#[laravel::test]
async fn the_status_filter_shows_only_matching_plans(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(TreatmentPlan::factory() { title: "Plano Alpha" })
        .recycle(&user)
        .await?;
    create!(TreatmentPlan::factory() { title: "Plano Beta", status: TreatmentPlanStatus::Approved })
        .recycle(&user)
        .await?;

    app.get("/treatment-plans?status=approved")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("plans.data", 1)
        .equals("plans.data.0.title", "Plano Beta")
        .equals("filters.status", "approved");

    app.get("/treatment-plans?status=bogus")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("plans.data", 2);

    Ok(())
}

#[laravel::test]
async fn plans_of_archived_patients_stay_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;
    create!(TreatmentPlan::factory() { patient: &archived, user: &user }).await?;

    app.get("/treatment-plans")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("plans.data", 0)
        .equals("hasPatients", false);

    Ok(())
}

#[laravel::test]
async fn the_empty_list_knows_whether_there_are_patients(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/treatment-plans")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("plans.data", 0)
        .equals("hasPatients", false);

    create!(Patient::factory() { user: &user }).await?;

    app.get("/treatment-plans")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("plans.data", 0)
        .equals("hasPatients", true);

    Ok(())
}

#[laravel::test]
async fn plans_are_paginated_fifteen_at_a_time(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    for _ in 0..16 {
        create!(TreatmentPlan::factory() { patient: &patient, user: &user }).await?;
    }

    app.get("/treatment-plans")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("plans.data", 15);

    app.get("/treatment-plans?page=2")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("plans.data", 1);

    Ok(())
}
