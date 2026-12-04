use app::models::User;
use app::support::two_factor;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn user_with_two_factor(secret: &str) -> laravel::Result<User> {
    let codes = ["recovery-code-1".to_owned(), "recovery-code-2".to_owned()];

    create!(User::factory() {
        email: "marina@exemplo.com.br",
        two_factor_secret: two_factor::encrypt_secret(secret)?,
        two_factor_recovery_codes: two_factor::encrypt_recovery_codes(&codes)?,
        two_factor_confirmed_at: laravel::now(),
    })
    .await
}

fn pending_login(user: &User) -> serde_json::Value {
    json!({ "login": { "id": user.id, "remember": false } })
}

#[laravel::test]
async fn a_password_alone_does_not_log_in_a_two_factor_user(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor(&two_factor::generate_secret()).await?;

    app.post("/login")
        .form([("email", "marina@exemplo.com.br"), ("password", "password")])
        .await
        .assert_redirect_to("/two-factor-challenge")
        .assert_session_has("login.id", user.id)
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn an_unconfirmed_setup_does_not_challenge_the_login(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        email: "marina@exemplo.com.br",
        two_factor_secret: two_factor::encrypt_secret(&two_factor::generate_secret())?,
    })
    .await?;

    app.post("/login")
        .form([("email", "marina@exemplo.com.br"), ("password", "password")])
        .await
        .assert_redirect_to("/inicio")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn the_challenge_needs_a_pending_login(app: Application) {
    app.get("/two-factor-challenge").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_challenge_page_renders(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor(&two_factor::generate_secret()).await?;

    app.get("/two-factor-challenge")
        .with_session(pending_login(&user))
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/TwoFactorChallenge");

    Ok(())
}

#[laravel::test]
async fn an_authenticator_code_completes_the_login(app: Application) -> laravel::Result<()> {
    let secret = two_factor::generate_secret();
    let user = user_with_two_factor(&secret).await?;

    let login = app
        .post("/login")
        .form([("email", "marina@exemplo.com.br"), ("password", "password")])
        .await;

    app.post("/two-factor-challenge")
        .with_cookies_from(&login)
        .form([("code", two_factor::current_code(&secret).unwrap().as_str())])
        .await
        .assert_redirect_to("/inicio")
        .assert_session_missing("login.id")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_wrong_code_is_rejected(app: Application) -> laravel::Result<()> {
    let secret = two_factor::generate_secret();
    let user = user_with_two_factor(&secret).await?;
    let now = laravel::now().timestamp().as_second();
    let valid: Vec<String> = [-60, -30, 0, 30, 60]
        .into_iter()
        .filter_map(|offset| two_factor::code_at(&secret, now + offset))
        .collect();
    let wrong = ["000000", "111111", "222222", "333333", "444444", "555555"]
        .into_iter()
        .find(|code| !valid.iter().any(|valid| valid == code))
        .unwrap();

    app.post("/two-factor-challenge")
        .with_session(pending_login(&user))
        .form([("code", wrong)])
        .await
        .assert_invalid_messages(&[(
            "code",
            "O código fornecido para a autenticação de dois fatores é inválido.",
        )])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_code_cannot_be_used_twice(app: Application) -> laravel::Result<()> {
    let secret = two_factor::generate_secret();
    let user = user_with_two_factor(&secret).await?;
    let code = two_factor::current_code(&secret).unwrap();

    app.post("/two-factor-challenge")
        .with_session(pending_login(&user))
        .form([("code", code.as_str())])
        .await
        .assert_authenticated_as(&user);

    app.post("/two-factor-challenge")
        .with_session(pending_login(&user))
        .form([("code", code.as_str())])
        .await
        .assert_invalid(&["code"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_recovery_code_logs_in_once(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor(&two_factor::generate_secret()).await?;

    app.post("/two-factor-challenge")
        .with_session(pending_login(&user))
        .form([("recovery_code", "recovery-code-1")])
        .await
        .assert_redirect_to("/inicio")
        .assert_authenticated_as(&user);

    let codes = two_factor::recovery_codes(&User::find_or_fail(user.id).await?)?;

    assert_eq!(codes.len(), 2);
    assert!(!codes.contains(&"recovery-code-1".to_owned()));
    assert!(codes.contains(&"recovery-code-2".to_owned()));

    app.post("/two-factor-challenge")
        .with_session(pending_login(&user))
        .form([("recovery_code", "recovery-code-1")])
        .await
        .assert_invalid_messages(&[(
            "recovery_code",
            "O código de recuperação de dois fatores fornecido foi inválido.",
        )])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn repeated_attempts_are_throttled(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor(&two_factor::generate_secret()).await?;

    for _ in 0..5 {
        app.post("/two-factor-challenge")
            .with_session(pending_login(&user))
            .form([("recovery_code", "wrong")])
            .await;
    }

    app.post("/two-factor-challenge")
        .with_session(pending_login(&user))
        .form([("recovery_code", "recovery-code-2")])
        .await
        .assert_invalid(&["recovery_code"])
        .assert_guest();

    Ok(())
}
