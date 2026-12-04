use app::mail::VerifyYourEmail;
use app::models::User;
use laravel::auth::MustVerifyEmail;
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_verification_notice_renders_for_an_unverified_professional(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;

    app.get("/email/verify")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/VerifyEmail")
        .equals("email", user.email.as_str());

    Ok(())
}

#[laravel::test]
async fn a_verified_professional_skips_the_notice(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/email/verify")
        .acting_as(&user)
        .await
        .assert_redirect_to("/inicio");

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/email/verify").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn a_new_verification_link_is_emailed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;

    app.post("/email/verification-notification")
        .acting_as(&user)
        .from("/email/verify")
        .await
        .assert_redirect_to("/email/verify")
        .assert_session_has(
            "status",
            "Um novo link de verificação foi enviado para o endereço de e-mail que você forneceu durante o processo de cadastro.",
        );

    mail.assert_queued_where::<VerifyYourEmail>(|queued| {
        queued.has_to(&user.email)
            && queued.subject() == "Verifique seu endereço de e-mail"
            && queued.mailable().url.contains(&format!("/email/verify/{}/", user.id))
            && queued.html().is_some_and(|html| {
                html.contains("Por favor, clique no botão abaixo para verificar seu endereço de e-mail.")
            })
    });

    Ok(())
}

#[laravel::test]
async fn a_verified_professional_gets_no_new_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/email/verification-notification")
        .acting_as(&user)
        .await
        .assert_redirect_to("/inicio");

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn resending_is_throttled(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let user = User::factory().unverified().create().await?;

    for _ in 0..6 {
        app.post("/email/verification-notification")
            .acting_as(&user)
            .await
            .assert_redirect();
    }

    app.post("/email/verification-notification")
        .acting_as(&user)
        .await
        .assert_status(429);

    Ok(())
}

#[laravel::test]
async fn the_emailed_link_verifies_the_address(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;
    let link = request_link(&app, &mail, &user).await;

    app.get(&link).acting_as(&user).await.assert_redirect_to("/inicio");

    assert!(User::find_or_fail(user.id).await?.has_verified_email());

    Ok(())
}

#[laravel::test]
async fn a_tampered_link_is_rejected(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;
    let link = request_link(&app, &mail, &user).await;
    let tampered = link.replace(&format!("/email/verify/{}/", user.id), "/email/verify/0/");

    app.get(&tampered).acting_as(&user).await.assert_status(403);

    assert!(!User::find_or_fail(user.id).await?.has_verified_email());

    Ok(())
}

#[laravel::test]
async fn another_professionals_link_is_rejected(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;
    let other = User::factory().unverified().create().await?;
    let link = request_link(&app, &mail, &user).await;

    app.get(&link).acting_as(&other).await.assert_status(403);

    assert!(!User::find_or_fail(user.id).await?.has_verified_email());
    assert!(!User::find_or_fail(other.id).await?.has_verified_email());

    Ok(())
}

/// The PHP app's `verified` middleware never stopped anyone, because its
/// `User` does not implement `MustVerifyEmail`.
#[laravel::test]
async fn an_unverified_professional_still_reaches_the_app(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;

    app.get("/inicio").acting_as(&user).await.assert_ok();
    app.get("/patients").acting_as(&user).await.assert_ok();

    Ok(())
}

async fn request_link(app: &Application, mail: &mail::MailFake, user: &User) -> String {
    app.post("/email/verification-notification")
        .acting_as(user)
        .await
        .assert_redirect();

    mail.queued::<VerifyYourEmail>()[0].mailable().url.clone()
}
