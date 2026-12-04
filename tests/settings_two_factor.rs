use app::models::User;
use app::support::two_factor;
use laravel::model::create;
use laravel::testing::prelude::*;

fn fresh_confirmation() -> serde_json::Value {
    json!({ "auth": { "password_confirmed_at": laravel::now().timestamp().as_second() } })
}

async fn user_in_setup(secret: &str) -> laravel::Result<User> {
    create!(User::factory() {
        two_factor_secret: two_factor::encrypt_secret(secret)?,
        two_factor_recovery_codes: two_factor::encrypt_recovery_codes(&two_factor::generate_recovery_codes())?,
    })
    .await
}

async fn user_with_two_factor(codes: &[&str]) -> laravel::Result<User> {
    let codes: Vec<String> = codes.iter().map(|code| (*code).to_owned()).collect();

    create!(User::factory() {
        two_factor_secret: two_factor::encrypt_secret(&two_factor::generate_secret())?,
        two_factor_recovery_codes: two_factor::encrypt_recovery_codes(&codes)?,
        two_factor_confirmed_at: laravel::now(),
    })
    .await
}

/// A six-digit code that no period in the accepted window produces.
fn wrong_code(secret: &str) -> String {
    let now = laravel::now().timestamp().as_second();
    let valid: Vec<String> = [-60, -30, 0, 30, 60]
        .into_iter()
        .filter_map(|offset| two_factor::code_at(secret, now + offset))
        .collect();

    ["000000", "111111", "222222", "333333"]
        .into_iter()
        .find(|code| !valid.iter().any(|valid| valid == code))
        .unwrap()
        .to_owned()
}

#[laravel::test]
async fn the_section_stays_locked_until_the_password_is_confirmed(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor(&["recovery-code-1"]).await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("twoFactor.enabled", true)
        .equals("twoFactor.unlocked", false)
        .equals("twoFactor.recoveryCodes", json!([]));

    Ok(())
}

#[laravel::test]
async fn confirming_the_password_unlocks_the_section(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/password-confirmation")
        .acting_as(&user)
        .form([("password", "errada")])
        .await
        .assert_invalid_messages(&[("password", "A senha fornecida estava incorreta.")])
        .assert_session_missing("auth.password_confirmed_at");

    app.post("/settings/password-confirmation")
        .acting_as(&user)
        .from("/settings")
        .form([("password", "password")])
        .await
        .assert_redirect_back_without_errors()
        .assert_session_present("auth.password_confirmed_at");

    Ok(())
}

#[laravel::test]
async fn enabling_needs_a_fresh_password_confirmation(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/two-factor")
        .acting_as(&user)
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;

    assert!(user.two_factor_secret.is_none());

    Ok(())
}

#[laravel::test]
async fn enabling_starts_a_setup_with_a_qr_code_and_key(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/two-factor")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;
    let secret = two_factor::secret(&user)?.expect("a secret was stored");

    assert_eq!(secret.len(), 16);
    assert_eq!(two_factor::recovery_codes(&user)?.len(), 8);
    assert!(user.two_factor_confirmed_at.is_none());
    assert!(!two_factor::is_enabled(&user));

    app.get("/settings")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .await
        .assert_inertia()
        .equals("twoFactor.enabled", false)
        .equals("twoFactor.setup.setupKey", secret.as_str())
        .satisfies("twoFactor.setup.qrCodeSvg", |svg: String| svg.starts_with("<svg"));

    Ok(())
}

#[laravel::test]
async fn a_valid_code_confirms_the_setup(app: Application) -> laravel::Result<()> {
    let secret = two_factor::generate_secret();
    let user = user_in_setup(&secret).await?;
    let code = two_factor::current_code(&secret).unwrap();

    app.post("/settings/two-factor/confirmation")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .form([("code", code.as_str())])
        .await
        .assert_redirect()
        .assert_valid(&["code"]);

    let user = User::find_or_fail(user.id).await?;

    assert!(two_factor::is_enabled(&user));

    Ok(())
}

#[laravel::test]
async fn a_wrong_code_does_not_confirm_the_setup(app: Application) -> laravel::Result<()> {
    let secret = two_factor::generate_secret();
    let user = user_in_setup(&secret).await?;

    app.post("/settings/two-factor/confirmation")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .form([("code", wrong_code(&secret).as_str())])
        .await
        .assert_invalid_messages(&[(
            "code",
            "O código fornecido para a autenticação de dois fatores é inválido.",
        )]);

    app.post("/settings/two-factor/confirmation")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .form([("code", "123")])
        .await
        .assert_invalid(&["code"]);

    let user = User::find_or_fail(user.id).await?;

    assert!(user.two_factor_confirmed_at.is_none());

    Ok(())
}

#[laravel::test]
async fn confirming_needs_a_fresh_password_confirmation(app: Application) -> laravel::Result<()> {
    let secret = two_factor::generate_secret();
    let user = user_in_setup(&secret).await?;
    let code = two_factor::current_code(&secret).unwrap();

    app.post("/settings/two-factor/confirmation")
        .acting_as(&user)
        .form([("code", code.as_str())])
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;

    assert!(user.two_factor_confirmed_at.is_none());

    Ok(())
}

#[laravel::test]
async fn recovery_codes_show_once_the_password_is_confirmed(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor(&["recovery-code-1"]).await?;

    app.get("/settings")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .await
        .assert_inertia()
        .equals("twoFactor.unlocked", true)
        .equals("twoFactor.recoveryCodes", json!(["recovery-code-1"]));

    Ok(())
}

#[laravel::test]
async fn recovery_codes_can_be_regenerated(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor(&["recovery-code-1"]).await?;

    app.post("/settings/two-factor/recovery-codes")
        .acting_as(&user)
        .await
        .assert_redirect();

    let unchanged = User::find_or_fail(user.id).await?;
    assert_eq!(two_factor::recovery_codes(&unchanged)?, ["recovery-code-1"]);

    app.post("/settings/two-factor/recovery-codes")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;
    let codes = two_factor::recovery_codes(&user)?;

    assert_eq!(codes.len(), 8);
    assert!(!codes.contains(&"recovery-code-1".to_owned()));
    assert!(codes.iter().all(|code| code.len() == 21 && code.as_bytes()[10] == b'-'));

    Ok(())
}

#[laravel::test]
async fn two_factor_can_be_disabled(app: Application) -> laravel::Result<()> {
    let user = user_with_two_factor(&["recovery-code-1"]).await?;

    app.delete("/settings/two-factor")
        .acting_as(&user)
        .await
        .assert_redirect();

    assert!(two_factor::is_enabled(&User::find_or_fail(user.id).await?));

    app.delete("/settings/two-factor")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .await
        .assert_redirect();

    let user = User::find_or_fail(user.id).await?;

    assert!(user.two_factor_secret.is_none());
    assert!(user.two_factor_recovery_codes.is_none());
    assert!(user.two_factor_confirmed_at.is_none());

    Ok(())
}

#[laravel::test]
async fn guests_cannot_manage_two_factor(app: Application) {
    app.post("/settings/two-factor").await.assert_redirect_to("/login");
    app.post("/settings/password-confirmation")
        .form([("password", "password")])
        .await
        .assert_redirect_to("/login");
}
