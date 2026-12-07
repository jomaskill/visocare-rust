use app::models::{GoogleCalendarConnection, OAuthIdentity, User};
use app::support::google::{Intent, PendingAuthorization};
use laravel::http::client::{self, HttpFake};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

const GENERIC_ERROR: &str = "Não foi possível entrar com o Google. Tente novamente.";
const LINK_FAILED_ERROR: &str = "Não foi possível conectar a conta Google. Tente novamente.";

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

fn fresh_confirmation() -> serde_json::Value {
    json!({ "auth": { "password_confirmed_at": laravel::now().timestamp().as_second() } })
}

/// A link round trip `user` already started, as the session holds it.
fn pending_link(user: &User) -> (PendingAuthorization, serde_json::Value) {
    let pending = PendingAuthorization::start(Intent::Link, Some(user.id));
    let session = json!({ "google_oauth": { "pending": pending } });

    (pending, session)
}

fn google_answers(subject: &str, email: &str, email_verified: bool) -> HttpFake {
    client::fake()
        .with(
            "www.googleapis.com/oauth2/v4/token",
            json!({ "access_token": "fake-token", "expires_in": 3599, "scope": "openid email" }),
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

async fn identity_for(user: &User, subject: &str) -> laravel::Result<OAuthIdentity> {
    create!(OAuthIdentity::factory() {
        user_id: user.id,
        provider_subject: subject,
        provider_email: "profissional@example.com",
    })
    .await
}

#[laravel::test(app = configured)]
async fn an_unlinked_professional_is_offered_the_connection(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("googleAccount.available", true)
        .equals("googleAccount.identity", json!(null))
        .equals("googleAccount.passwordConfirmed", false);

    Ok(())
}

#[laravel::test(app = unconfigured)]
async fn the_section_is_hidden_while_google_is_off_and_nothing_is_linked(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleAccount.available", false)
        .equals("googleAccount.identity", json!(null));

    Ok(())
}

#[laravel::test(app = unconfigured)]
async fn a_linked_account_stays_visible_after_google_is_switched_off(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let identity = identity_for(&user, "google-sub-1").await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleAccount.available", false)
        .equals("googleAccount.identity.email", "profissional@example.com")
        .equals(
            "googleAccount.identity.linkedOn",
            identity.linked_at.strftime("%d/%m/%Y").to_string(),
        );

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_guest_cannot_start_a_link(app: Application) {
    app.get("/settings/security/google/connect")
        .await
        .assert_redirect_to("/login");
}

#[laravel::test(app = configured)]
async fn linking_needs_a_fresh_password_confirmation(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings/security/google/connect")
        .acting_as(&user)
        .await
        .assert_redirect_to("/settings#conta-google")
        .assert_session_missing("google_oauth.pending");

    Ok(())
}

#[laravel::test(app = unconfigured)]
async fn the_link_route_404s_while_google_is_off(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings/security/google/connect")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_confirmed_professional_is_sent_to_google_to_link(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let response = app
        .get("/settings/security/google/connect")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .await;

    response.assert_redirect_contains("https://accounts.google.com/o/oauth2/auth?");

    let location = response.header("location").expect("a redirect");
    let pending: PendingAuthorization = serde_json::from_value(
        response
            .session("google_oauth.pending")
            .cloned()
            .expect("pending stored"),
    )?;

    assert_eq!(pending.intent, Intent::Link);
    assert_eq!(pending.user_id, Some(user.id));
    assert!(location.contains("scope=openid+email&"));
    assert!(!location.contains("access_type"));

    Ok(())
}

#[laravel::test(app = configured)]
async fn the_callback_links_exactly_one_identity(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (pending, session) = pending_link(&user);
    let _http = google_answers("google-sub-2", "profissional@example.com", true);

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/Profile")
        .flash("googleConnection", "connected")
        .equals("googleAccount.identity.email", "profissional@example.com");

    let rows = OAuthIdentity::query()
        .filter(OAuthIdentity::user_id.eq(user.id))
        .get()
        .await?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].provider_subject, "google-sub-2");

    Ok(())
}

#[laravel::test(app = configured)]
async fn the_callback_returns_to_the_section(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (pending, session) = pending_link(&user);
    let _http = google_answers("google-sub-3", "profissional@example.com", true);

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .await
        .assert_redirect_to("/settings#conta-google");

    Ok(())
}

#[laravel::test(app = configured)]
async fn an_unverified_email_is_not_stored(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (pending, session) = pending_link(&user);
    let _http = google_answers("google-sub-4", "nao-verificado@example.com", false);

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .await
        .assert_redirect_to("/settings#conta-google");

    let identity = OAuthIdentity::google_for(&user).await?.expect("linked");
    assert!(identity.provider_email.is_none());

    Ok(())
}

#[laravel::test(app = configured)]
async fn an_account_linked_to_another_professional_is_refused(app: Application) -> laravel::Result<()> {
    let other = User::factory().create().await?;
    identity_for(&other, "google-sub-5").await?;
    let user = User::factory().create().await?;
    let (pending, session) = pending_link(&user);
    let _http = google_answers("google-sub-5", "profissional@example.com", true);

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .follow_redirects()
        .await
        .assert_inertia()
        .equals(
            "errors.google",
            "Esta conta Google já está conectada a outra conta VisoCare.",
        );

    assert!(OAuthIdentity::google_for(&user).await?.is_none());
    assert_eq!(
        OAuthIdentity::google_for(&other)
            .await?
            .expect("untouched")
            .provider_subject,
        "google-sub-5"
    );

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_professional_with_another_account_linked_must_disconnect_first(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    identity_for(&user, "their-own-sub").await?;
    let (pending, session) = pending_link(&user);
    let _http = google_answers("a-different-sub", "outra@example.com", true);

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .follow_redirects()
        .await
        .assert_inertia()
        .equals(
            "errors.google",
            "Sua conta já tem uma conta Google conectada. Desconecte-a antes de conectar outra.",
        );

    assert_eq!(
        OAuthIdentity::google_for(&user).await?.expect("kept").provider_subject,
        "their-own-sub"
    );

    Ok(())
}

#[laravel::test(app = configured)]
async fn relinking_the_same_account_is_a_quiet_success(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    identity_for(&user, "google-sub-6").await?;
    let (pending, session) = pending_link(&user);
    let _http = google_answers("google-sub-6", "profissional@example.com", true);

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("googleConnection", "connected")
        .missing("errors.google");

    assert_eq!(
        OAuthIdentity::query()
            .filter(OAuthIdentity::user_id.eq(user.id))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_link_started_by_someone_else_is_refused(app: Application) -> laravel::Result<()> {
    let initiator = User::factory().create().await?;
    let signed_in = User::factory().create().await?;
    let (pending, session) = pending_link(&initiator);
    let _http = google_answers("google-sub-7", "profissional@example.com", true);

    app.get(callback_url(&pending.state))
        .acting_as(&signed_in)
        .with_session(session)
        .follow_redirects()
        .await
        .assert_inertia()
        .equals("errors.google", LINK_FAILED_ERROR);

    assert_eq!(OAuthIdentity::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_link_callback_with_nobody_signed_in_is_refused(app: Application) -> laravel::Result<()> {
    let initiator = User::factory().create().await?;
    let (pending, session) = pending_link(&initiator);
    let _http = google_answers("google-sub-8", "profissional@example.com", true);

    app.get(callback_url(&pending.state))
        .with_session(session)
        .await
        .assert_redirect_to("/settings#conta-google");

    assert_eq!(OAuthIdentity::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_forged_state_is_refused_without_touching_google(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, session) = pending_link(&user);
    let http = client::fake();

    app.get(callback_url("forged-state"))
        .acting_as(&user)
        .with_session(session)
        .follow_redirects()
        .await
        .assert_inertia()
        .equals("errors.google", GENERIC_ERROR);

    http.assert_nothing_sent();
    assert_eq!(OAuthIdentity::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = configured)]
async fn unlinking_removes_the_identity_and_blocks_the_auto_link(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    identity_for(&user, "google-sub-9").await?;
    let password = user.password.clone();

    app.delete("/settings/security/google")
        .acting_as(&user)
        .from("/settings")
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Conta Google desconectada.")
        .equals("googleAccount.identity", json!(null));

    let user = User::find_or_fail(user.id).await?;
    assert!(OAuthIdentity::google_for(&user).await?.is_none());
    assert!(user.google_auto_link_blocked_at.is_some());
    assert_eq!(user.password, password);

    Ok(())
}

#[laravel::test(app = configured)]
async fn unlinking_never_touches_another_professional(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    identity_for(&user, "google-sub-10").await?;
    let other = User::factory().create().await?;
    identity_for(&other, "google-sub-11").await?;

    app.delete("/settings/security/google")
        .acting_as(&user)
        .await
        .assert_redirect();

    assert!(OAuthIdentity::google_for(&other).await?.is_some());
    assert!(
        User::find_or_fail(other.id)
            .await?
            .google_auto_link_blocked_at
            .is_none()
    );

    Ok(())
}

#[laravel::test(app = configured)]
async fn unlinking_with_nothing_linked_changes_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.delete("/settings/security/google")
        .acting_as(&user)
        .from("/settings")
        .follow_redirects()
        .await
        .assert_inertia()
        .missing_flash("toast");

    let blocked: Option<Timestamp> = User::find_or_fail(user.id).await?.google_auto_link_blocked_at;
    assert!(blocked.is_none());

    Ok(())
}

#[laravel::test(app = configured)]
async fn unlinking_never_touches_the_calendar_connection(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    identity_for(&user, "google-sub-12").await?;
    create!(GoogleCalendarConnection::factory() { user_id: user.id }).await?;
    let http = client::fake();

    app.delete("/settings/security/google")
        .acting_as(&user)
        .await
        .assert_redirect();

    assert!(GoogleCalendarConnection::for_user(&user).await?.is_some());
    http.assert_nothing_sent();

    Ok(())
}
