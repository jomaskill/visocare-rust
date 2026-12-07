use app::models::{Patient, PatientContact, PatientFollowUpStatus, Procedure, ProcedureCategory, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::{Value, json};

/// Ten in the morning in São Paulo on Wednesday 16 September 2026.
fn on_the_sixteenth(app: &Application) {
    app.travel_to("2026-09-16T13:00:00Z".parse::<Timestamp>().expect("a valid timestamp"));
}

async fn treated_with_toxin(user: &User, name: &str, on: civil::Date) -> laravel::Result<Patient> {
    let patient = create!(Patient::factory() { user: user, name: name }).await?;
    create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
        procedure_date: on,
    })
    .await?;

    Ok(patient)
}

#[laravel::test]
async fn an_overdue_return_is_booked_from_today_never_a_past_date(app: Application) -> laravel::Result<()> {
    on_the_sixteenth(&app);
    let user = User::factory().create().await?;
    treated_with_toxin(&user, "Vencida Desde Maio", civil::date(2026, 5, 1)).await?;

    app.get("/patients")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("today", "2026-09-16")
        .equals("patients.data.0.returnBadge.overdue", true)
        .equals(
            "patients.data.0.returnBooking",
            json!({
                "category": "toxina_botulinica",
                "scheduledOn": "2026-09-16",
                "scheduledOnLabel": "16 de setembro",
            }),
        );

    Ok(())
}

#[laravel::test]
async fn an_upcoming_return_is_booked_on_its_expected_day(app: Application) -> laravel::Result<()> {
    on_the_sixteenth(&app);
    let user = User::factory().create().await?;
    treated_with_toxin(&user, "Em Dia", civil::date(2026, 5, 20)).await?;
    create!(Patient::factory() { user: &user, name: "Sem Procedimento" }).await?;

    app.get("/patients")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("patients.data.0.name", "Em Dia")
        .equals("patients.data.0.returnBooking.scheduledOn", "2026-09-20")
        .equals("patients.data.0.returnBooking.scheduledOnLabel", "20 de setembro")
        .equals("patients.data.1.name", "Sem Procedimento")
        .equals("patients.data.1.returnBooking", Value::Null);

    Ok(())
}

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
