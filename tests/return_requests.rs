use app::jobs::google_calendar::ExportAppointmentToGoogle;
use app::models::{
    Appointment, GoogleCalendarConnection, Patient, PreferredDay, PreferredPeriod, Procedure, ProcedureCategory,
    ResultPage, ReturnRequest, User,
};
use laravel::model::create;
use laravel::queue;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil;

/// A patient whose toxin is due on 10/09/2026, six days before "today".
async fn due_patient(app: &Application) -> laravel::Result<(User, Patient)> {
    app.travel_to(civil::date(2026, 9, 16).at(10, 0, 0, 0).in_tz("America/Sao_Paulo")?);

    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user, name: "Marina Prado" }).await?;
    create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
        procedure_date: civil::date(2026, 5, 10),
    })
    .await?;

    Ok((user, patient))
}

async fn opened_page(app: &Application, patient: &Patient) -> laravel::Result<(String, TestResponse)> {
    let page = create!(ResultPage::factory() { patient: patient }).await?;
    let link = format!("/meu-resultado/{}", page.token);
    let locked = app.get(&link).await;
    let opened = app
        .post(format!("{link}/identidade"))
        .from(&link)
        .with_cookies_from(&locked)
        .form([("cpf", "529.982.247-25"), ("birth_date", "1990-05-17")])
        .follow_redirects()
        .await;

    Ok((link, opened))
}

fn wish(category: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![
        ("category", category),
        ("preferred_days[]", "seg"),
        ("preferred_days[]", "qua"),
        ("preferred_period", "manha"),
        ("note", "Prefiro depois das 9h"),
    ]
}

fn booking(patient: &Patient) -> Vec<(&'static str, String)> {
    vec![
        ("patient_id", patient.id.to_string()),
        ("scheduled_on", "2026-09-21".to_owned()),
        ("starts_at", "14:30".to_owned()),
        ("duration_minutes", "60".to_owned()),
        ("visit_type", "retorno".to_owned()),
        ("category", "toxina_botulinica".to_owned()),
    ]
}

#[laravel::test]
async fn a_patient_asks_to_come_back_once(app: Application) -> laravel::Result<()> {
    let (user, patient) = due_patient(&app).await?;
    let (link, opened) = opened_page(&app, &patient).await?;

    opened
        .assert_inertia()
        .equals("record.returns.0.requested", false)
        .equals("record.returns.0.bookedFor", json!(null));

    for _ in 0..2 {
        app.post(format!("{link}/retornos"))
            .from(&link)
            .with_cookies_from(&opened)
            .form(wish("toxina_botulinica"))
            .follow_redirects()
            .await
            .assert_inertia()
            .equals("record.returns.0.requested", true);
    }

    let requests = ReturnRequest::query().get().await?;

    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].patient_id, patient.id);
    assert_eq!(requests[0].expected_return, civil::date(2026, 9, 10));
    assert_eq!(*requests[0].preferred_days, vec![PreferredDay::Seg, PreferredDay::Qua]);
    assert_eq!(requests[0].preferred_period, PreferredPeriod::Manha);

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("returnRequests", 1)
        .equals("returnRequests.0.patientName", "Marina Prado")
        .equals("returnRequests.0.category", "toxina_botulinica")
        .equals("returnRequests.0.preference", "Seg, Qua · Manhã")
        .equals("returnRequests.0.note", "Prefiro depois das 9h")
        .equals("returnRequests.0.scheduleOn", "2026-09-16");

    app.get("/inicio")
        .acting_as(&User::factory().create().await?)
        .await
        .assert_inertia()
        .has_count("returnRequests", 0);

    Ok(())
}

#[laravel::test]
async fn asking_requires_the_identity_check_and_an_expected_return(app: Application) -> laravel::Result<()> {
    let (_, patient) = due_patient(&app).await?;
    let (link, opened) = opened_page(&app, &patient).await?;

    app.post(format!("{link}/retornos"))
        .form(wish("toxina_botulinica"))
        .await
        .assert_forbidden();

    app.post(format!("{link}/retornos"))
        .from(&link)
        .with_cookies_from(&opened)
        .form(wish("laser"))
        .await
        .assert_invalid(&["category"]);

    assert_eq!(ReturnRequest::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn booking_the_visit_answers_the_request_and_cancelling_reopens_it(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (user, patient) = due_patient(&app).await?;
    create!(GoogleCalendarConnection::factory() { user: &user }).await?;
    let request = create!(ReturnRequest::factory() { patient: &patient }).await?;
    let (link, opened) = opened_page(&app, &patient).await?;

    app.post("/appointments")
        .acting_as(&user)
        .from("/inicio")
        .form(booking(&patient))
        .await
        .assert_redirect_back_without_errors();

    let appointment = Appointment::query().first_or_fail().await?;

    assert_eq!(
        ReturnRequest::find_or_fail(request.id).await?.appointment_id,
        Some(appointment.id)
    );
    queue.assert_pushed::<ExportAppointmentToGoogle>();
    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("returnRequests", 0);
    app.get(&link)
        .with_cookies_from(&opened)
        .await
        .assert_inertia()
        .equals("record.returns.0.requested", false)
        .equals("record.returns.0.bookedFor", "21 de setembro de 2026 às 14:30");

    app.post(format!("/appointments/{}/outcome", appointment.id))
        .acting_as(&user)
        .form([("outcome", "cancelado")])
        .await
        .assert_redirect();

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("returnRequests", 1);
    app.get(&link)
        .with_cookies_from(&opened)
        .await
        .assert_inertia()
        .equals("record.returns.0.requested", true)
        .equals("record.returns.0.bookedFor", json!(null));

    Ok(())
}

#[laravel::test]
async fn a_visit_for_another_category_leaves_the_request_waiting(app: Application) -> laravel::Result<()> {
    let (user, patient) = due_patient(&app).await?;
    let request = create!(ReturnRequest::factory() {
        patient: &patient,
        category: ProcedureCategory::LipsFilling,
    })
    .await?;

    app.post("/appointments")
        .acting_as(&user)
        .form(booking(&patient))
        .await
        .assert_redirect();

    assert_eq!(ReturnRequest::find_or_fail(request.id).await?.appointment_id, None);

    Ok(())
}

#[laravel::test]
async fn only_the_patients_professional_dismisses_a_request(app: Application) -> laravel::Result<()> {
    let (user, patient) = due_patient(&app).await?;
    let request = create!(ReturnRequest::factory() { patient: &patient }).await?;
    let path = format!("/return-requests/{}", request.id);

    app.delete(&path)
        .acting_as(&User::factory().create().await?)
        .await
        .assert_not_found();
    assert!(ReturnRequest::find_or_fail(request.id).await?.dismissed_at.is_none());

    app.delete(&path).acting_as(&user).await.assert_redirect();
    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("returnRequests", 0);

    Ok(())
}
