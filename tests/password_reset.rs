use app::mail::ResetYourPassword;
use app::models::User;
use laravel::hash;
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_forgot_password_page_renders(app: Application) {
    app.get("/forgot-password")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/ForgotPassword");
}

#[laravel::test]
async fn a_reset_link_is_emailed_to_the_professional(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .from("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect_back_without_errors();

    mail.assert_queued_where::<ResetYourPassword>(|queued| {
        queued.has_to(&user.email)
            && queued.subject() == "Redefinição de senha"
            && queued.mailable().url.contains("/reset-password/")
            && queued
                .html()
                .is_some_and(|html| html.contains("O link para redefinir a senha vai expirar em 60 minutos."))
    });

    Ok(())
}

#[laravel::test]
async fn an_unknown_email_gets_the_same_answer_and_no_mail(app: Application) {
    let mail = mail::fake();

    app.post("/forgot-password")
        .from("/forgot-password")
        .form([("email", "ninguem@example.com")])
        .await
        .assert_redirect_back_without_errors()
        .assert_session_has(
            "status",
            "Se houver uma conta com este e-mail, enviamos um link para redefinir a senha.",
        );

    mail.assert_nothing_sent();
}

#[laravel::test]
async fn the_reset_page_carries_the_token_and_email(app: Application) {
    app.get("/reset-password/abc123?email=emily%40example.com")
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/ResetPassword")
        .equals("token", "abc123")
        .equals("email", "emily@example.com");
}

#[laravel::test]
async fn a_professional_resets_their_password_from_the_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let token = request_token(&app, &mail, &user).await;

    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "NovaSenha2026"),
            ("password_confirmation", "NovaSenha2026"),
        ])
        .await
        .assert_redirect_to("/login");

    let user = User::find_or_fail(user.id).await?;

    assert!(hash::check("NovaSenha2026", &user.password).await);

    Ok(())
}

#[laravel::test]
async fn an_invalid_token_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/reset-password")
        .form([
            ("token", "nao-e-um-token"),
            ("email", user.email.as_str()),
            ("password", "NovaSenha2026"),
            ("password_confirmation", "NovaSenha2026"),
        ])
        .await
        .assert_invalid(&["email"]);

    let user = User::find_or_fail(user.id).await?;

    assert!(hash::check("password", &user.password).await);

    Ok(())
}

#[laravel::test]
async fn a_weak_new_password_is_rejected(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let token = request_token(&app, &mail, &user).await;

    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "fraca"),
            ("password_confirmation", "fraca"),
        ])
        .await
        .assert_invalid(&["password"]);

    Ok(())
}

#[laravel::test]
async fn signed_in_professionals_are_sent_home(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/forgot-password").acting_as(&user).await.assert_redirect();

    Ok(())
}

async fn request_token(app: &Application, mail: &mail::MailFake, user: &User) -> String {
    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect();

    let emails = mail.queued::<ResetYourPassword>();
    let url = &emails[0].mailable().url;

    url.split("/reset-password/")
        .nth(1)
        .and_then(|rest| rest.split('?').next())
        .expect("the reset link carries a token")
        .to_string()
}
