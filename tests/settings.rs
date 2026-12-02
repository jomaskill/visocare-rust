use app::models::{ProfessionalCouncil, User};
use app::support::signatures::professional_terms;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_settings_page_renders(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/Profile")
        .has("councils")
        .has("electronicTerms");

    Ok(())
}

#[laravel::test]
async fn guests_cannot_reach_the_settings_page(app: Application) {
    app.get("/settings").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn a_professional_updates_their_data(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.patch("/settings/profile")
        .acting_as(&user)
        .form([
            ("name", "Emily Beatriz"),
            ("title", "Dra."),
            ("council", "cro"),
            ("council_registration", "MG-069427"),
            ("cpf", "529.982.247-25"),
        ])
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;

    assert_eq!(user.name, "Emily Beatriz");
    assert_eq!(user.title.as_deref(), Some("Dra."));
    assert_eq!(user.council, Some(ProfessionalCouncil::Cro));
    assert_eq!(user.professional_registration().as_deref(), Some("CRO MG-069427"));

    Ok(())
}

#[laravel::test]
async fn an_invalid_cpf_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.patch("/settings/profile")
        .acting_as(&user)
        .form([
            ("name", "Emily Beatriz"),
            ("council", "cro"),
            ("council_registration", "MG-069427"),
            ("cpf", "111.111.111-11"),
        ])
        .await
        .assert_invalid(&["cpf"]);

    Ok(())
}

#[laravel::test]
async fn a_registration_from_another_council_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.patch("/settings/profile")
        .acting_as(&user)
        .form([
            ("name", "Emily Beatriz"),
            ("council", "cro"),
            ("council_registration", "CRM MG-123456"),
        ])
        .await
        .assert_invalid(&["council_registration"]);

    Ok(())
}

#[laravel::test]
async fn the_council_and_its_registration_are_required(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.patch("/settings/profile")
        .acting_as(&user)
        .form([("name", "Emily Beatriz")])
        .await
        .assert_invalid(&["council", "council_registration"]);

    Ok(())
}

#[laravel::test]
async fn accepting_the_electronic_terms_records_the_evidence(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/electronic-terms")
        .acting_as(&user)
        .with_ip([203, 0, 113, 7])
        .form([("accepted", "1")])
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;

    assert!(user.has_accepted_electronic_terms(professional_terms::CURRENT_VERSION));
    assert_eq!(user.electronic_terms_ip.as_deref(), Some("203.0.113.7"));
    assert_eq!(
        user.electronic_terms_hash,
        Some(app::support::signatures::hash(professional_terms::CURRENT_TEXT)),
    );

    Ok(())
}

#[laravel::test]
async fn the_terms_checkbox_must_be_ticked(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/electronic-terms")
        .acting_as(&user)
        .form([("accepted", "0")])
        .await
        .assert_invalid(&["accepted"]);

    Ok(())
}

#[laravel::test]
async fn a_signature_is_saved_and_removed(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { signature_data: None::<String> }).await?;

    app.put("/settings/signature")
        .acting_as(&user)
        .form([("signature_data", "data:image/png;base64,iVBORw0KGgo=")])
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;
    assert!(user.signature_data.is_some());

    app.delete("/settings/signature")
        .acting_as(&user)
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;
    assert!(user.signature_data.is_none());

    Ok(())
}

#[laravel::test]
async fn a_signature_must_be_an_image(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/settings/signature")
        .acting_as(&user)
        .form([("signature_data", "https://example.com/assinatura.png")])
        .await
        .assert_invalid(&["signature_data"]);

    Ok(())
}
