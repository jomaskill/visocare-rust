use app::http::handlers::waitlist;
use app::models::{
    EvaluationRequest, Patient, PatientContact, PricePage, ProfessionalCouncil, ServiceCatalogItem, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

const SETTINGS: &str = "/settings/price-page";

async fn dentist() -> laravel::Result<User> {
    create!(User::factory() {
        name: "Emily Souza",
        council: ProfessionalCouncil::Cro,
        council_registration: "MG-069427",
    })
    .await
}

async fn biomedic() -> laravel::Result<User> {
    create!(User::factory() {
        name: "Bruno Lima",
        council: ProfessionalCouncil::Crbm,
        council_registration: "12345",
    })
    .await
}

async fn toxin_of(user: &User) -> laravel::Result<ServiceCatalogItem> {
    create!(ServiceCatalogItem::factory() {
        user: user,
        name: "Toxina Botulínica",
        unit: "região",
        default_price: 90_000,
    })
    .await
}

fn page_of(page: &PricePage) -> String {
    format!("/quanto-custa/{}", page.slug)
}

fn request_with(token: &str, service: i64) -> Vec<(&'static str, String)> {
    vec![
        ("name", "Ana Costa".to_owned()),
        ("phone", "(31) 99999-8888".to_owned()),
        ("services[]", service.to_string()),
        ("preferred_days[]", "sex".to_owned()),
        ("preferred_period", "tarde".to_owned()),
        ("note", "Tenho medo de agulha".to_owned()),
        ("consent", "1".to_owned()),
        ("t", token.to_owned()),
    ]
}

#[laravel::test]
async fn a_dentists_page_never_shows_a_price(app: Application) -> laravel::Result<()> {
    let user = dentist().await?;
    let toxin = toxin_of(&user).await?;

    app.put(SETTINGS)
        .acting_as(&user)
        .from(SETTINGS)
        .form([
            ("intro", PricePage::DEFAULT_INTRO.to_owned()),
            ("evaluation", PricePage::DEFAULT_EVALUATION.to_owned()),
            ("services[]", toxin.id.to_string()),
            ("show_prices", "1".to_owned()),
            ("published", "1".to_owned()),
        ])
        .await
        .assert_redirect_back_without_errors();

    let page = PricePage::query().first_or_fail().await?;
    assert!(page.slug.starts_with("emily-souza-"));
    assert!(!page.show_prices);

    app.get(page_of(&page))
        .await
        .assert_inertia()
        .component("price-pages/Show")
        .equals("services.0.name", "Toxina Botulínica")
        .equals("services.0.price", json!(null));

    app.put(SETTINGS)
        .acting_as(&user)
        .from(SETTINGS)
        .form([
            ("intro", "A partir de R$ 900"),
            ("evaluation", "Avaliação gratuita"),
            ("published", "1"),
        ])
        .await
        .assert_invalid(&["intro"]);

    Ok(())
}

#[laravel::test]
async fn a_saved_price_disappears_once_the_professional_is_a_dentist(app: Application) -> laravel::Result<()> {
    let user = dentist().await?;
    let toxin = toxin_of(&user).await?;
    let page = create!(PricePage::factory() {
        user: &user,
        intro: "A partir de R$ 900",
        services: vec![toxin.id],
        show_prices: true,
    })
    .await?;

    app.get(page_of(&page))
        .await
        .assert_inertia()
        .equals("intro", json!(null))
        .equals("services.0.price", json!(null));

    Ok(())
}

#[laravel::test]
async fn another_council_may_choose_to_show_prices(app: Application) -> laravel::Result<()> {
    let user = biomedic().await?;
    let toxin = toxin_of(&user).await?;
    let page = create!(PricePage::factory() {
        user: &user,
        services: vec![toxin.id],
        show_prices: true,
    })
    .await?;

    app.get(page_of(&page))
        .await
        .assert_inertia()
        .equals("services.0.price", "R$ 900,00 por região");

    Ok(())
}

#[laravel::test]
async fn a_page_needs_a_registration_and_stays_hidden_until_published(app: Application) -> laravel::Result<()> {
    let unregistered = create!(User::factory() {
        council: None::<ProfessionalCouncil>,
        council_registration: None::<String>,
    })
    .await?;

    app.put(SETTINGS)
        .acting_as(&unregistered)
        .from(SETTINGS)
        .form([
            ("intro", PricePage::DEFAULT_INTRO),
            ("evaluation", PricePage::DEFAULT_EVALUATION),
            ("published", "1"),
        ])
        .await
        .assert_invalid(&["published"]);

    let draft = create!(PricePage::factory() { published_at: None::<laravel::time::Timestamp> }).await?;
    app.get(page_of(&draft)).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_request_waits_on_the_dashboard_until_the_person_is_registered(app: Application) -> laravel::Result<()> {
    let user = dentist().await?;
    let toxin = toxin_of(&user).await?;
    let page = create!(PricePage::factory() { user: &user, services: vec![toxin.id] }).await?;
    let token = waitlist::form_token()?;
    app.travel(5.seconds());

    // Sent twice: the second corrects the first.
    for _ in 0..2 {
        app.post(format!("{}/avaliacao", page_of(&page)))
            .form(request_with(&token, toxin.id))
            .await
            .assert_redirect();
    }

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("evaluationRequests", 1)
        .equals("evaluationRequests.0.name", "Ana Costa")
        .equals("evaluationRequests.0.services", "Toxina Botulínica")
        .equals("evaluationRequests.0.note", "Tenho medo de agulha");

    let request = EvaluationRequest::query().first_or_fail().await?;
    app.post(format!("/evaluation-requests/{}/patient", request.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    let patient = Patient::query().first_or_fail().await?;
    assert_eq!(patient.name, "Ana Costa");
    assert_eq!(patient.phone.as_deref(), Some("(31) 99999-8888"));
    let contact = PatientContact::query().first_or_fail().await?;
    assert!(contact.body.contains("Tenho medo de agulha"));

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("evaluationRequests", 0);

    Ok(())
}

#[laravel::test]
async fn someone_already_registered_is_not_registered_twice(app: Application) -> laravel::Result<()> {
    let user = dentist().await?;
    let known = create!(Patient::factory() { user: &user, name: "Ana Costa Lima", phone: "31 99999-8888" }).await?;
    let daughter = create!(EvaluationRequest::factory() { user: &user, name: "Júlia Costa" }).await?;
    let same = create!(EvaluationRequest::factory() { user: &user, name: "ana costa" }).await?;

    for request in [&daughter, &same] {
        app.post(format!("/evaluation-requests/{}/patient", request.id))
            .acting_as(&user)
            .await
            .assert_redirect();
    }

    assert_eq!(Patient::query().count().await?, 2);
    assert_eq!(
        EvaluationRequest::find_or_fail(same.id).await?.patient_id,
        Some(known.id)
    );

    Ok(())
}

#[laravel::test]
async fn bots_and_requests_without_consent_are_not_recorded(app: Application) -> laravel::Result<()> {
    let page = PricePage::factory().create().await?;
    let path = format!("{}/avaliacao", page_of(&page));
    let token = waitlist::form_token()?;

    // Too fast, with the same answer a person gets.
    app.post(&path).form(request_with(&token, 0)).await.assert_redirect();
    app.travel(5.seconds());

    let mut trapped = request_with(&token, 0);
    trapped.push(("website", "https://spam.example".to_owned()));
    app.post(&path).form(trapped).await.assert_redirect();

    let mut unwilling = request_with(&token, 0);
    unwilling.retain(|(field, _)| *field != "consent");
    app.post(&path)
        .from(&page_of(&page))
        .form(unwilling)
        .await
        .assert_invalid(&["consent"]);

    assert_eq!(EvaluationRequest::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn another_professional_cannot_touch_a_request(app: Application) -> laravel::Result<()> {
    let request = EvaluationRequest::factory().create().await?;
    let stranger = User::factory().create().await?;

    app.post(format!("/evaluation-requests/{}/patient", request.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.delete(format!("/evaluation-requests/{}", request.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.delete(format!("/evaluation-requests/{}", request.id))
        .acting_as(&User::find_or_fail(request.user_id).await?)
        .await
        .assert_redirect();
    assert!(
        EvaluationRequest::find_or_fail(request.id)
            .await?
            .dismissed_at
            .is_some()
    );

    Ok(())
}
