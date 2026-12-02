use app::models::{Patient, PatientFollowUpStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

#[laravel::test]
async fn guests_cannot_list_patients(app: Application) {
    app.get("/patients").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn a_professional_sees_their_active_patients_by_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Patient::factory() { user: &user, name: "Bruna Lima" }).await?;
    create!(Patient::factory() { user: &user, name: "Ana Souza" }).await?;
    create!(Patient::factory().archived() { user: &user, name: "Carla Arquivada" }).await?;
    create!(Patient::factory() { name: "Paciente de Outra Clínica" }).await?;

    app.get("/patients")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("patients/Index")
        .has_count("patients.data", 2)
        .equals("patients.data.0.name", "Ana Souza")
        .equals("patients.data.1.name", "Bruna Lima")
        .equals("filters.filter", "all");

    Ok(())
}

#[laravel::test]
async fn the_search_matches_name_phone_or_cpf(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Patient::factory() { user: &user, name: "Ana Souza", phone: "(31) 99999-0001", cpf: None::<String> })
        .await?;
    create!(Patient::factory() { user: &user, name: "Bruna Lima", phone: "(31) 98888-0002", cpf: "529.982.247-25" })
        .await?;

    for (term, expected) in [
        ("souza", "Ana Souza"),
        ("98888", "Bruna Lima"),
        ("529.982", "Bruna Lima"),
    ] {
        app.get(format!("/patients?busca={term}"))
            .acting_as(&user)
            .await
            .assert_inertia()
            .has_count("patients.data", 1)
            .equals("patients.data.0.name", expected)
            .equals("filters.search", term);
    }

    Ok(())
}

#[laravel::test]
async fn the_archived_view_lists_only_archived_patients(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Patient::factory() { user: &user, name: "Ana Souza" }).await?;
    create!(Patient::factory().archived() { user: &user, name: "Carla Arquivada" }).await?;

    app.get("/patients?filtro=archived")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("patients.data", 1)
        .equals("patients.data.0.name", "Carla Arquivada")
        .equals("filters.filter", "archived");

    Ok(())
}

#[laravel::test]
async fn an_unknown_filter_falls_back_to_every_patient(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Patient::factory() { user: &user }).await?;

    app.get("/patients?filtro=bogus")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("patients.data", 1)
        .equals("filters.filter", "all");

    Ok(())
}

#[laravel::test]
async fn patients_are_paginated_twenty_at_a_time(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for _ in 0..21 {
        create!(Patient::factory() { user: &user }).await?;
    }

    app.get("/patients")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("patients.data", 20);

    app.get("/patients?page=2")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("patients.data", 1);

    Ok(())
}

#[laravel::test]
async fn each_row_shows_the_follow_up_state(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Patient::factory() {
        user: &user,
        name: "Ana Souza",
        follow_up_status: PatientFollowUpStatus::AguardandoResposta,
        follow_up_contact_on: civil::date(2026, 12, 15),
    })
    .await?;

    app.get("/patients")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("patients.data.0.initial", "A")
        .equals("patients.data.0.followUpStatus", "aguardando_resposta")
        .equals("patients.data.0.followUpLabel", "Aguardando resposta")
        .equals("patients.data.0.nextContact", "15/12/2026");

    Ok(())
}
