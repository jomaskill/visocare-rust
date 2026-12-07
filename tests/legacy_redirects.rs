use app::models::User;
use laravel::testing::prelude::*;

/// Fortify's home, and the link on every Google Calendar event the PHP app wrote.
#[laravel::test]
async fn the_old_dashboard_moved_to_inicio_for_good(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_status(301)
        .assert_redirect_to("/inicio");

    Ok(())
}

#[laravel::test]
async fn a_guest_on_the_old_dashboard_is_asked_to_sign_in(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_old_profile_page_opens_the_settings(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings/profile")
        .acting_as(&user)
        .await
        .assert_redirect_to("/settings");

    Ok(())
}

#[laravel::test]
async fn the_old_security_page_opens_the_security_tab(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings/security")
        .acting_as(&user)
        .await
        .assert_status(302)
        .assert_redirect_to("/settings#seguranca");

    Ok(())
}
