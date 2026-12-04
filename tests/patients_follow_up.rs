use app::models::{Patient, PatientFollowUpStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

#[laravel::test]
async fn the_record_shows_where_the_follow_up_stands(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() {
        user: &user,
        follow_up_status: PatientFollowUpStatus::AguardandoResposta,
        follow_up_contact_on: civil::date(2026, 10, 15),
    })
    .await?;

    app.get(format!("/patients/{}", patient.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("followUp.status", "aguardando_resposta")
        .equals("followUp.contactOn", "2026-10-15")
        .has_count("followUp.statuses", 3)
        .equals("followUp.statuses.2.value", "sem_interesse")
        .equals("followUp.statuses.2.label", "Sem interesse");

    let fresh = create!(Patient::factory() { user: &user }).await?;

    app.get(format!("/patients/{}", fresh.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("followUp.status", "a_contatar")
        .equals("followUp.contactOn", "");

    Ok(())
}

#[laravel::test]
async fn the_panel_sets_and_clears_the_next_contact_date(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.put(format!("/patients/{}/follow-up", patient.id))
        .acting_as(&user)
        .from(&format!("/patients/{}", patient.id))
        .form([("status", "sem_interesse"), ("contact_on", "2026-10-15")])
        .await
        .assert_redirect_back_without_errors();

    let saved = Patient::find_or_fail(patient.id).await?;

    assert_eq!(saved.follow_up_status, PatientFollowUpStatus::SemInteresse);
    assert_eq!(saved.follow_up_contact_on, Some(civil::date(2026, 10, 15)));

    app.put(format!("/patients/{}/follow-up", patient.id))
        .acting_as(&user)
        .from(&format!("/patients/{}", patient.id))
        .form([("status", "sem_interesse"), ("contact_on", "")])
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(Patient::find_or_fail(patient.id).await?.follow_up_contact_on, None);

    Ok(())
}

#[laravel::test]
async fn changing_the_status_from_the_list_keeps_the_next_contact_date(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() {
        user: &user,
        follow_up_contact_on: civil::date(2026, 10, 15),
    })
    .await?;

    app.put(format!("/patients/{}/follow-up", patient.id))
        .acting_as(&user)
        .from("/patients")
        .form([("status", "aguardando_resposta")])
        .await
        .assert_redirect_back_without_errors();

    let saved = Patient::find_or_fail(patient.id).await?;

    assert_eq!(saved.follow_up_status, PatientFollowUpStatus::AguardandoResposta);
    assert_eq!(saved.follow_up_contact_on, Some(civil::date(2026, 10, 15)));

    Ok(())
}

#[laravel::test]
async fn an_unknown_state_or_a_malformed_date_is_rejected_without_a_write(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.put(format!("/patients/{}/follow-up", patient.id))
        .acting_as(&user)
        .form([("status", "invalido"), ("contact_on", "2026-10-15")])
        .await
        .assert_invalid(&["status"]);

    app.put(format!("/patients/{}/follow-up", patient.id))
        .acting_as(&user)
        .form([("status", "sem_interesse"), ("contact_on", "15/10/2026")])
        .await
        .assert_invalid(&["contact_on"]);

    let saved = Patient::find_or_fail(patient.id).await?;

    assert_eq!(saved.follow_up_status, PatientFollowUpStatus::AContatar);
    assert_eq!(saved.follow_up_contact_on, None);

    Ok(())
}

#[laravel::test]
async fn another_professional_cannot_set_the_next_contact_date(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = Patient::factory().create().await?;

    app.put(format!("/patients/{}/follow-up", patient.id))
        .acting_as(&user)
        .form([("status", "sem_interesse"), ("contact_on", "2026-10-15")])
        .await
        .assert_not_found();

    let saved = Patient::find_or_fail(patient.id).await?;

    assert_eq!(saved.follow_up_status, PatientFollowUpStatus::AContatar);
    assert_eq!(saved.follow_up_contact_on, None);

    Ok(())
}
