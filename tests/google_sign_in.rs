use app::mail::GoogleAccountConnected;
use app::models::{OAuthIdentity, User};
use app::support::google::{Intent, PendingAuthorization};
use app::support::two_factor;
use laravel::http::client::{self, HttpFake};
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

const GENERIC_ERROR: &str = "Não foi possível entrar com o Google. Tente novamente.";
const NOT_LINKED_ERROR: &str =
    "Não encontramos uma conta VisoCare ativa conectada a esta conta Google. Entre com e-mail e senha.";

fn configured() -> Application {
    app::testing::configure()
        .with_env("GOOGLE_CLIENT_ID", "test-client-id.apps.googleusercontent.com")
        .with_env("GOOGLE_CLIENT_SECRET", "test-client-secret")
        .with_env("GOOGLE_REDIRECT_URI", "")
        .create()
}

fn unconfigured() -> Application {
    app::testing::configure()
        .with_env("GOOGLE_CLIENT_ID", "")
        .with_env("GOOGLE_CLIENT_SECRET", "")
        .create()
}

/// A login round trip already sent to Google, as the session holds it.
fn pending_login() -> (PendingAuthorization, serde_json::Value) {
    let pending = PendingAuthorization::start(Intent::Login, None);
    let session = json!({ "google_oauth": { "pending": pending } });

    (pending, session)
}

/// Google's token and userinfo endpoints, answering for the given account.
fn google_answers(subject: &str, email: &str, email_verified: bool) -> HttpFake {
    client::fake()
        .with(
            "www.googleapis.com/oauth2/v4/token",
            json!({ "access_token": "fake-token", "expires_in": 3599, "scope": "openid email", "token_type": "Bearer" }),
        )
        .with(
            "www.googleapis.com/oauth2/v3/userinfo*",
            json!({ "sub": subject, "email": email, "email_verified": email_verified }),
        )
        .prevent_stray_requests()
}

fn callback_url(state: &str) -> String {
    format!("/auth/google/callback?state={state}&code=test-auth-code")
}

async fn linked_professional(subject: &str) -> laravel::Result<User> {
    let user = create!(User::factory() { email: "dra.ana@example.com" }).await?;

    create!(OAuthIdentity::factory() {
        user_id: user.id,
        provider_subject: subject,
    })
    .await?;

    Ok(user)
}

#[laravel::test(app = unconfigured)]
async fn the_google_routes_404_until_credentials_are_set(app: Application) {
    app.get("/auth/google/redirect").await.assert_not_found();
    app.get("/auth/google/callback?state=x&code=y").await.assert_not_found();
}

#[laravel::test(app = unconfigured)]
async fn the_login_page_hides_google_until_credentials_are_set(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("googleSignInEnabled", false);
}

#[laravel::test(app = configured)]
async fn the_login_page_offers_google_once_credentials_are_set(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("googleSignInEnabled", true);
}

#[laravel::test(app = configured)]
async fn the_redirect_sends_the_exact_scopes_and_pkce_challenge(app: Application) {
    let response = app.get("/auth/google/redirect").await;

    response.assert_redirect_contains("https://accounts.google.com/o/oauth2/auth?");

    let pending: PendingAuthorization = serde_json::from_value(
        response
            .session("google_oauth.pending")
            .cloned()
            .expect("pending stored"),
    )
    .expect("pending shape");
    let location = response.header("location").expect("a redirect");

    assert_eq!(pending.intent, Intent::Login);
    assert!(location.contains("client_id=test-client-id.apps.googleusercontent.com"));
    assert!(location.contains("redirect_uri=http"));
    assert!(location.contains("auth%2Fgoogle%2Fcallback"));
    assert!(location.contains("scope=openid+email&"));
    assert!(location.contains("response_type=code"));
    assert!(location.contains(&format!("state={}", pending.state)));
    assert!(location.contains(&format!("code_challenge={}", pending.code_challenge())));
    assert!(location.contains("code_challenge_method=S256"));
    assert!(location.contains("prompt=select_account"));
    assert!(!location.contains("access_type"));
    assert!(!location.contains("profile"));
}

#[laravel::test(app = configured)]
async fn a_signed_in_professional_is_not_sent_to_google(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/auth/google/redirect")
        .acting_as(&user)
        .await
        .assert_redirect_to("/inicio");

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_linked_professional_signs_in_with_google(app: Application) -> laravel::Result<()> {
    let user = linked_professional("google-sub-1").await?;
    let (pending, session) = pending_login();
    let http = google_answers("google-sub-1", "dra.ana@example.com", true);

    app.get(callback_url(&pending.state))
        .with_session(session)
        .await
        .assert_redirect_to("/inicio")
        .assert_session_missing("google_oauth.pending")
        .assert_authenticated_as(&user);

    http.assert_sent(|request| {
        request.url().starts_with("https://www.googleapis.com/oauth2/v4/token")
            && request.data()["code"] == "test-auth-code"
            && request.data()["code_verifier"] == pending.code_verifier.as_str()
            && request.data()["grant_type"] == "authorization_code"
    });
    http.assert_sent(|request| {
        request
            .url()
            .starts_with("https://www.googleapis.com/oauth2/v3/userinfo")
            && request.has_header("authorization", "Bearer fake-token")
    });

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_professional_with_two_factor_is_challenged_not_logged_in(app: Application) -> laravel::Result<()> {
    let user = linked_professional("google-sub-2").await?;
    let codes = ["recovery-code-1".to_owned()];
    let mut stored = User::find_or_fail(user.id).await?;
    update!(stored {
        two_factor_secret: two_factor::encrypt_secret(&two_factor::generate_secret())?,
        two_factor_recovery_codes: two_factor::encrypt_recovery_codes(&codes)?,
        two_factor_confirmed_at: laravel::now(),
    })
    .await?;
    let (pending, session) = pending_login();
    let _http = google_answers("google-sub-2", "dra.ana@example.com", true);

    let challenged = app.get(callback_url(&pending.state)).with_session(session).await;

    challenged
        .assert_redirect_to("/two-factor-challenge")
        .assert_session_has("login.id", user.id)
        .assert_session_has("login.remember", false)
        .assert_guest();

    app.post("/two-factor-challenge")
        .with_cookies_from(&challenged)
        .form([("recovery_code", "recovery-code-1")])
        .await
        .assert_redirect_to("/inicio")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test(app = configured)]
async fn an_unlinked_google_account_is_refused_and_no_account_is_created(app: Application) -> laravel::Result<()> {
    let (pending, session) = pending_login();
    let _http = google_answers("unknown-sub", "ninguem@example.com", true);

    app.get(callback_url(&pending.state))
        .with_session(session)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    assert_eq!(User::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_refusal_shows_its_message_on_the_login_page(app: Application) {
    let (pending, session) = pending_login();
    let _http = google_answers("unknown-sub", "ninguem@example.com", true);

    app.get(callback_url(&pending.state))
        .with_session(session)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/Login")
        .equals("errors.google", NOT_LINKED_ERROR);
}

#[laravel::test(app = configured)]
async fn a_disabled_professional_is_refused_like_an_unlinked_one(app: Application) -> laravel::Result<()> {
    let user = linked_professional("google-sub-3").await?;
    let mut stored = User::find_or_fail(user.id).await?;
    update!(stored {
        disabled_at: laravel::now()
    })
    .await?;
    let (pending, session) = pending_login();
    let _http = google_answers("google-sub-3", "dra.ana@example.com", true);

    app.get(callback_url(&pending.state))
        .with_session(session)
        .follow_redirects()
        .await
        .assert_guest()
        .assert_inertia()
        .equals("errors.google", NOT_LINKED_ERROR);

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_signed_in_professional_is_never_switched_to_another_account(app: Application) -> laravel::Result<()> {
    let signed_in = User::factory().create().await?;
    linked_professional("google-sub-4").await?;
    let (pending, session) = pending_login();
    let http = google_answers("google-sub-4", "dra.ana@example.com", true);

    app.get(callback_url(&pending.state))
        .with_session(session)
        .acting_as(&signed_in)
        .await
        .assert_redirect_to("/inicio")
        // `acting_as` never writes the session, so nobody new was logged into it...
        .assert_guest();

    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_verified_email_match_auto_links_and_signs_in(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "Dra.Ana@Example.com" }).await?;
    let (pending, session) = pending_login();
    let _http = google_answers("google-sub-5", "dra.ana@example.com", true);
    let mail = mail::fake();

    app.get(callback_url(&pending.state))
        .with_session(session)
        .await
        .assert_redirect_to("/inicio")
        .assert_authenticated_as(&user);

    let identity = OAuthIdentity::google_for(&user).await?.expect("linked");
    assert_eq!(identity.provider_subject, "google-sub-5");
    assert_eq!(identity.provider_email.as_deref(), Some("dra.ana@example.com"));

    mail.assert_sent_times::<GoogleAccountConnected>(1);
    mail.assert_sent_where::<GoogleAccountConnected>(|sent| {
        sent.has_to("Dra.Ana@Example.com")
            && sent.subject() == "Conta Google conectada à sua conta VisoCare"
            && sent
                .html()
                .is_some_and(|html| html.contains("dra.ana@example.com") && html.contains("#conta-google"))
    });

    Ok(())
}

#[laravel::test(app = configured)]
async fn an_unverified_email_match_links_nothing(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "dra.ana@example.com" }).await?;
    let (pending, session) = pending_login();
    let _http = google_answers("google-sub-6", "dra.ana@example.com", false);
    let mail = mail::fake();

    app.get(callback_url(&pending.state))
        .with_session(session)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    assert!(OAuthIdentity::google_for(&user).await?.is_none());
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_professional_who_disconnected_google_is_not_auto_linked(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {
        email: "dra.ana@example.com",
        google_auto_link_blocked_at: laravel::now(),
    })
    .await?;
    let (pending, session) = pending_login();
    let _http = google_answers("google-sub-7", "dra.ana@example.com", true);

    app.get(callback_url(&pending.state))
        .with_session(session)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    assert!(OAuthIdentity::google_for(&user).await?.is_none());

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_professional_with_another_google_account_is_not_auto_linked(app: Application) -> laravel::Result<()> {
    let user = linked_professional("their-own-sub").await?;
    let (pending, session) = pending_login();
    let _http = google_answers("a-different-sub", "dra.ana@example.com", true);

    app.get(callback_url(&pending.state))
        .with_session(session)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    let identity = OAuthIdentity::google_for(&user).await?.expect("still linked");
    assert_eq!(identity.provider_subject, "their-own-sub");

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_callback_without_a_pending_authorization_is_refused_without_touching_google(app: Application) {
    let http = client::fake();

    app.get(callback_url("whatever"))
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    http.assert_nothing_sent();
}

#[laravel::test(app = configured)]
async fn a_mismatched_state_is_refused_and_the_state_cannot_be_retried(app: Application) {
    let (pending, session) = pending_login();
    let http = google_answers("google-sub-8", "dra.ana@example.com", true);

    let mismatched = app.get(callback_url("forged-state")).with_session(session).await;

    mismatched
        .assert_redirect_to("/login")
        .assert_session_missing("google_oauth.pending");

    app.get(callback_url(&pending.state))
        .with_cookies_from(&mismatched)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    http.assert_nothing_sent();
}

#[laravel::test(app = configured)]
async fn an_expired_pending_authorization_is_refused(app: Application) {
    let (mut pending, _) = pending_login();
    pending.created_at -= PendingAuthorization::LIFETIME_SECONDS + 1;
    let http = client::fake();

    app.get(callback_url(&pending.state))
        .with_session(json!({ "google_oauth": { "pending": pending } }))
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    http.assert_nothing_sent();
}

#[laravel::test(app = configured)]
async fn a_cancelled_consent_is_refused(app: Application) {
    let (pending, session) = pending_login();
    let http = client::fake();

    app.get(format!(
        "/auth/google/callback?state={}&error=access_denied",
        pending.state
    ))
    .with_session(session)
    .follow_redirects()
    .await
    .assert_guest()
    .assert_inertia()
    .equals("errors.google", GENERIC_ERROR);

    http.assert_nothing_sent();
}

#[laravel::test(app = configured)]
async fn a_failed_token_exchange_is_refused(app: Application) {
    let (pending, session) = pending_login();
    let _http = client::fake()
        .with(
            "www.googleapis.com/oauth2/v4/token",
            client::response().status(400).json(json!({ "error": "invalid_grant" })),
        )
        .prevent_stray_requests();

    app.get(callback_url(&pending.state))
        .with_session(session)
        .follow_redirects()
        .await
        .assert_guest()
        .assert_inertia()
        .equals("errors.google", GENERIC_ERROR);
}

#[laravel::test(app = configured)]
async fn an_identity_without_a_subject_is_refused(app: Application) -> laravel::Result<()> {
    linked_professional("").await?;
    let (pending, session) = pending_login();
    let _http = google_answers("", "dra.ana@example.com", true);

    app.get(callback_url(&pending.state))
        .with_session(session)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_string_false_email_verified_is_read_as_unverified(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "dra.ana@example.com" }).await?;
    let (pending, session) = pending_login();
    let _http = client::fake()
        .with(
            "www.googleapis.com/oauth2/v4/token",
            json!({ "access_token": "fake-token", "expires_in": 3599 }),
        )
        .with(
            "www.googleapis.com/oauth2/v3/userinfo*",
            json!({ "sub": "google-sub-9", "email": "dra.ana@example.com", "email_verified": "false" }),
        );

    app.get(callback_url(&pending.state))
        .with_session(session)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    assert!(OAuthIdentity::google_for(&user).await?.is_none());

    Ok(())
}

#[laravel::test(app = configured)]
async fn relinking_clears_the_auto_link_block(_app: Application) -> laravel::Result<()> {
    let mut user = create!(User::factory() { google_auto_link_blocked_at: laravel::now() }).await?;
    let identity = app::support::google::Identity {
        subject: "google-sub-10".into(),
        email: Some("dra.ana@example.com".into()),
        email_verified: true,
    };

    app::actions::google_accounts::link(&mut user, &identity).await?;

    let blocked: Option<Timestamp> = User::find_or_fail(user.id).await?.google_auto_link_blocked_at;
    assert!(blocked.is_none());

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_google_account_cannot_be_linked_to_two_professionals(_app: Application) -> laravel::Result<()> {
    linked_professional("google-sub-11").await?;
    let mut other = User::factory().create().await?;
    let identity = app::support::google::Identity {
        subject: "google-sub-11".into(),
        email: None,
        email_verified: false,
    };

    let error = app::actions::google_accounts::link(&mut other, &identity)
        .await
        .expect_err("already linked elsewhere");

    assert_eq!(
        error.downcast_ref::<app::actions::google_accounts::AlreadyLinked>(),
        Some(&app::actions::google_accounts::AlreadyLinked::ToAnotherProfessional)
    );

    Ok(())
}
