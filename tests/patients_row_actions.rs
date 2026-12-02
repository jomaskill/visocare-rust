use app::models::{Patient, PatientContact, PatientFollowUpStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

#[laravel::test]
async fn recording_a_contact_logs_it_and_waits_for_a_reply(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(format!("/patients/{}/contacts", patient.id))
        .acting_as(&user)
        .from("/patients")
        .form([("body", "Liguei para confirmar o retorno.")])
        .await
        .assert_redirect_back_without_errors();

    let patient = Patient::find_or_fail(patient.id).await?;
    let contacts = patient.contacts().get().await?;

    assert_eq!(contacts.len(), 1);
    assert_eq!(contacts[0].body, "Liguei para confirmar o retorno.");
    assert_eq!(patient.follow_up_status, PatientFollowUpStatus::AguardandoResposta);
    assert!(patient.last_contacted_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_contact_needs_a_description(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(format!("/patients/{}/contacts", patient.id))
        .acting_as(&user)
        .form([("body", "")])
        .await
        .assert_invalid(&["body"]);

    assert_eq!(PatientContact::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_follow_up_status_can_be_changed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.put(format!("/patients/{}/follow-up", patient.id))
        .acting_as(&user)
        .from("/patients")
        .form([("status", "sem_interesse")])
        .await
        .assert_redirect_back_without_errors();

    let patient = Patient::find_or_fail(patient.id).await?;

    assert_eq!(patient.follow_up_status, PatientFollowUpStatus::SemInteresse);

    app.put(format!("/patients/{}/follow-up", patient.id))
        .acting_as(&user)
        .form([("status", "esquecido")])
        .await
        .assert_invalid(&["status"]);

    Ok(())
}

#[laravel::test]
async fn another_professionals_or_archived_patients_are_out_of_reach(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let someone_elses = Patient::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;

    for patient in [&someone_elses, &archived] {
        app.post(format!("/patients/{}/contacts", patient.id))
            .acting_as(&user)
            .form([("body", "Tentativa")])
            .await
            .assert_not_found();

        app.put(format!("/patients/{}/follow-up", patient.id))
            .acting_as(&user)
            .form([("status", "sem_interesse")])
            .await
            .assert_not_found();
    }

    assert_eq!(PatientContact::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn rows_link_to_whatsapp_when_the_phone_is_usable(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Patient::factory() { user: &user, name: "Ana Souza", phone: "(31) 99999-0001" }).await?;
    create!(Patient::factory() { user: &user, name: "Bruna Lima", phone: "9999" }).await?;

    app.get("/patients")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals(
            "patients.data.0.whatsappUrl",
            "https://wa.me/5531999990001?text=Ol%C3%A1%21%20Tudo%20bem%3F%20Podemos%20conversar%3F",
        )
        .equals("patients.data.1.whatsappUrl", Value::Null)
        .has_count("followUpStatuses", 3)
        .equals("followUpStatuses.1.label", "Aguardando resposta");

    Ok(())
}
