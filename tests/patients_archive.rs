use app::models::{Patient, PatientContact, PatientErasure, PatientFollowUpStatus, User};
use laravel::db::Json;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn archiving_keeps_the_record_and_scrubs_what_only_served_the_relationship(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() {
        user: &user,
        notes: "Prefere atendimento à tarde",
        follow_up_status: PatientFollowUpStatus::SemInteresse,
        last_contacted_at: laravel::now(),
    })
    .await?;
    create!(PatientContact::factory() { patient: &patient }).await?;
    create!(PatientContact::factory() { patient: &patient }).await?;
    let other = create!(Patient::factory() { user: &user }).await?;
    create!(PatientContact::factory() { patient: &other, body: "Contato do outro paciente" }).await?;

    app.post(format!("/patients/{}/archive", patient.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/patients");

    let archived = Patient::find_or_fail(patient.id).await?;

    assert!(archived.is_archived());
    assert!(archived.anonymised_at.is_some());
    assert_eq!(archived.archived_by_user_id, Some(user.id));
    assert_eq!(archived.phone, None);
    assert_eq!(archived.notes, None);
    assert_eq!(archived.logradouro, None);
    assert_eq!(archived.uf, None);
    assert_eq!(archived.last_contacted_at, None);
    assert_eq!(archived.contacts().count().await?, 0);

    // Kept: without these the retained documents belong to nobody.
    assert_eq!(archived.name, patient.name);
    assert_eq!(archived.cpf, patient.cpf);
    assert_eq!(archived.birth_date, patient.birth_date);
    assert_eq!(archived.slug, patient.slug);
    assert_eq!(archived.follow_up_status, PatientFollowUpStatus::SemInteresse);

    assert_eq!(other.contacts().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn an_archived_patient_leaves_the_clinic_workflow(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(format!("/patients/{}/archive", patient.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/patients");

    app.get("/patients")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("patients.data", 0);

    app.get("/patients?filtro=archived")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("patients.data", 1)
        .equals("patients.data.0.id", patient.id);

    app.get(format!("/patients/{}", patient.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn only_the_professionals_active_patients_can_be_archived(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let someone_elses = Patient::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;

    for patient in [&someone_elses, &archived] {
        app.post(format!("/patients/{}/archive", patient.id))
            .acting_as(&user)
            .await
            .assert_not_found();
    }

    let untouched = Patient::find_or_fail(someone_elses.id).await?;

    assert!(!untouched.is_archived());
    assert_eq!(untouched.phone, someone_elses.phone);

    Ok(())
}

#[laravel::test]
async fn archiving_needs_a_signed_in_professional(app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;

    app.post(format!("/patients/{}/archive", patient.id))
        .await
        .assert_redirect_to("/login");

    assert!(!Patient::find_or_fail(patient.id).await?.is_archived());

    Ok(())
}

#[laravel::test]
async fn an_erasure_answers_for_the_codes_it_was_left_for(_app: Application) -> laravel::Result<()> {
    let codes = Json(vec!["ABCD-1234".to_string(), "EFGH-5678".to_string()]);
    create!(PatientErasure::factory() { verification_codes: codes }).await?;

    assert!(PatientErasure::covers_code("EFGH-5678").await?);
    assert!(!PatientErasure::covers_code("ZZZZ-0000").await?);

    Ok(())
}
