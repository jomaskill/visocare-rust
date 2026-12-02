use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_login_page_renders(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/Login");
}

#[laravel::test]
async fn a_professional_logs_in(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "marina@exemplo.com.br" }).await?;

    app.post("/login")
        .form([("email", "Marina@Exemplo.com.br"), ("password", "password")])
        .await
        .assert_redirect_to("/inicio")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn wrong_credentials_are_rejected(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "marina@exemplo.com.br" }).await?;

    app.post("/login")
        .form([("email", "marina@exemplo.com.br"), ("password", "errada")])
        .await
        .assert_invalid_messages(&[(
            "email",
            "As credenciais indicadas não coincidem com as registradas no sistema.",
        )])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn repeated_failures_are_throttled(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "marina@exemplo.com.br" }).await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", "marina@exemplo.com.br"), ("password", "errada")])
            .await;
    }

    app.post("/login")
        .form([("email", "marina@exemplo.com.br"), ("password", "password")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn logged_in_professionals_skip_the_login_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/login").acting_as(&user).await.assert_redirect_to("/inicio");

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/inicio").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn a_professional_logs_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    Ok(())
}
