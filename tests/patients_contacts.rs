use app::models::{Patient, PatientContact, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

#[laravel::test]
async fn the_patient_page_lists_contacts_newest_first(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    create!(PatientContact::factory() { patient: &patient, body: "Primeira ligação", created_at: at("2026-03-10T13:00:00Z") })
        .await?;
    create!(PatientContact::factory() { patient: &patient, body: "Pediu para remarcar", created_at: at("2026-03-12T22:30:00Z") })
        .await?;
    PatientContact::factory().create().await?;

    app.get(format!("/patients/{}", patient.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("contacts", 2)
        .equals("contacts.0.body", "Pediu para remarcar")
        .equals("contacts.0.loggedAt", "12/03/2026 19:30")
        .equals("contacts.1.body", "Primeira ligação");

    Ok(())
}

#[laravel::test]
async fn a_contact_can_be_rewritten(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let contact = create!(PatientContact::factory() { patient: &patient, body: "Liguei" }).await?;

    app.put(format!("/patients/{}/contacts/{}", patient.id, contact.id))
        .acting_as(&user)
        .from(&format!("/patients/{}", patient.id))
        .form([("body", "Liguei e confirmou o retorno")])
        .await
        .assert_redirect_back_without_errors();

    let rewritten = PatientContact::find_or_fail(contact.id).await?;

    assert_eq!(rewritten.body, "Liguei e confirmou o retorno");
    assert_eq!(rewritten.created_at, contact.created_at);

    app.put(format!("/patients/{}/contacts/{}", patient.id, contact.id))
        .acting_as(&user)
        .form([("body", "")])
        .await
        .assert_invalid(&["body"]);

    Ok(())
}

#[laravel::test]
async fn deleting_a_contact_falls_back_to_the_previous_one(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, last_contacted_at: at("2026-03-12T22:30:00Z") }).await?;
    let older =
        create!(PatientContact::factory() { patient: &patient, created_at: at("2026-03-10T13:00:00Z") }).await?;
    let newest =
        create!(PatientContact::factory() { patient: &patient, created_at: at("2026-03-12T22:30:00Z") }).await?;

    app.delete(format!("/patients/{}/contacts/{}", patient.id, newest.id))
        .acting_as(&user)
        .from(&format!("/patients/{}", patient.id))
        .await
        .assert_redirect_back_without_errors();

    assert_eq!(
        Patient::find_or_fail(patient.id).await?.last_contacted_at,
        Some(older.created_at)
    );

    app.delete(format!("/patients/{}/contacts/{}", patient.id, older.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    assert_eq!(Patient::find_or_fail(patient.id).await?.last_contacted_at, None);
    assert_eq!(patient.contacts().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn contacts_of_other_patients_are_out_of_reach(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mine = create!(Patient::factory() { user: &user }).await?;
    let someone_elses = PatientContact::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;
    let archived_contact = create!(PatientContact::factory() { patient: &archived }).await?;

    for (patient, contact) in [
        (mine.id, someone_elses.id),
        (someone_elses.patient_id, someone_elses.id),
        (archived.id, archived_contact.id),
    ] {
        app.put(format!("/patients/{patient}/contacts/{contact}"))
            .acting_as(&user)
            .form([("body", "Tentativa")])
            .await
            .assert_not_found();

        app.delete(format!("/patients/{patient}/contacts/{contact}"))
            .acting_as(&user)
            .await
            .assert_not_found();
    }

    assert_eq!(PatientContact::query().count().await?, 2);

    Ok(())
}
