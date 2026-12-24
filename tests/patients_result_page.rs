use app::models::{Patient, ResultPage, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

fn endpoint(patient: &Patient) -> String {
    format!("/patients/{}/result-page", patient.id)
}

fn record(patient: &Patient) -> String {
    format!("/patients/{}", patient.id)
}

async fn patient_of(user: &User) -> laravel::Result<Patient> {
    create!(Patient::factory().challengeable() { user: user, phone: "(31) 99876-4321" }).await
}

#[laravel::test]
async fn creating_the_page_hands_over_a_link_the_patient_can_open(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;

    app.get(record(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("resultPage.link", json!(null))
        .equals("resultPage.blocker", json!(null));

    app.post(endpoint(&patient))
        .acting_as(&user)
        .from(&record(&patient))
        .await
        .assert_redirect_back_without_errors();

    let page = ResultPage::live_for(&patient).await?.expect("a live page");

    assert_eq!(page.token.len(), 40);

    app.get(record(&patient))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("resultPage.link.url", page.url())
        .has("resultPage.link.qrCode")
        .has("resultPage.link.whatsappUrl");

    app.get(format!("/meu-resultado/{}", page.token))
        .await
        .assert_ok()
        .assert_see("noindex")
        .assert_dont_see(&patient.name)
        .assert_inertia()
        .component("result-pages/Show")
        .equals("professional.name", user.name.clone());

    Ok(())
}

#[laravel::test]
async fn creating_twice_keeps_the_link_already_handed_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;
    let page = create!(ResultPage::factory() { patient: &patient }).await?;

    app.post(endpoint(&patient)).acting_as(&user).await.assert_redirect();

    let live = ResultPage::live_for(&patient).await?.expect("a live page");

    assert_eq!(live.id, page.id);
    assert_eq!(ResultPage::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn replacing_the_link_stops_the_old_one(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;
    let old = create!(ResultPage::factory() { patient: &patient }).await?;

    app.put(endpoint(&patient)).acting_as(&user).await.assert_redirect();

    let new = ResultPage::live_for(&patient).await?.expect("a live page");

    assert_ne!(new.token, old.token);
    app.get(format!("/meu-resultado/{}", old.token))
        .await
        .assert_not_found();
    app.get(format!("/meu-resultado/{}", new.token)).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_revoked_or_archived_patients_link_opens_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = patient_of(&user).await?;
    let page = create!(ResultPage::factory() { patient: &patient }).await?;

    app.delete(endpoint(&patient)).acting_as(&user).await.assert_redirect();

    assert!(ResultPage::live_for(&patient).await?.is_none());
    app.get(format!("/meu-resultado/{}", page.token))
        .await
        .assert_not_found();

    let archived = create!(Patient::factory().challengeable().archived() { user: &user }).await?;
    let page = create!(ResultPage::factory() { patient: &archived }).await?;

    app.get(format!("/meu-resultado/{}", page.token))
        .await
        .assert_not_found();
    app.get("/meu-resultado/desconhecido").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_patient_who_cannot_be_identified_gets_no_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let unidentified = create!(Patient::factory() { user: &user }).await?;
    let minor = create!(Patient::factory().challengeable() {
        user: &user,
        birth_date: civil::date(2015, 3, 10),
    })
    .await?;

    for patient in [&unidentified, &minor] {
        app.post(endpoint(patient))
            .acting_as(&user)
            .from(&record(patient))
            .await
            .assert_invalid(&["result_page"]);

        app.get(record(patient))
            .acting_as(&user)
            .await
            .assert_inertia()
            .has("resultPage.blocker");
    }

    assert_eq!(ResultPage::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn only_the_patients_professional_manages_the_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = Patient::factory().challengeable().create().await?;
    let page = create!(ResultPage::factory() { patient: &patient }).await?;

    app.post(endpoint(&patient)).acting_as(&user).await.assert_not_found();
    app.put(endpoint(&patient)).acting_as(&user).await.assert_not_found();
    app.delete(endpoint(&patient)).acting_as(&user).await.assert_not_found();
    app.post(endpoint(&patient)).await.assert_redirect_to("/login");

    let live = ResultPage::live_for(&patient).await?.expect("a live page");

    assert_eq!(live.token, page.token);

    Ok(())
}
