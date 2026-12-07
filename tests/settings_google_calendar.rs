use app::models::{
    Appointment, GoogleCalendarConnection, GoogleCalendarConnectionStatus, OAuthIdentity, Patient, User,
};
use app::support::google::oauth::CALENDAR_SCOPE;
use app::support::google::{Intent, PendingAuthorization};
use laravel::crypt;
use laravel::http::Method;
use laravel::http::client::{self, HttpFake};
use laravel::model::create;
use laravel::testing::prelude::*;

const CALENDAR_FAILED_ERROR: &str = "Não foi possível conectar sua agenda Google. Tente novamente.";
const CALENDARS_URL: &str = "https://www.googleapis.com/calendar/v3/calendars";
const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";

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

fn pending_calendar(user: &User) -> (PendingAuthorization, serde_json::Value) {
    let pending = PendingAuthorization::start(Intent::Calendar, Some(user.id));
    let session = json!({ "google_oauth": { "pending": pending } });

    (pending, session)
}

fn callback_url(state: &str) -> String {
    format!("/auth/google/callback?state={state}&code=test-auth-code")
}

/// Google's consent answers for a calendar grant, then whatever the Calendar
/// API answers.
fn consent(subject: &str, scope: &str, refresh_token: &str) -> HttpFake {
    client::fake()
        .with(
            "www.googleapis.com/oauth2/v4/token",
            json!({
                "access_token": "calendar-access",
                "refresh_token": refresh_token,
                "expires_in": 3600,
                "scope": scope,
                "token_type": "Bearer",
            }),
        )
        .with(
            "www.googleapis.com/oauth2/v3/userinfo*",
            json!({ "sub": subject, "email": "agenda@example.com", "email_verified": true }),
        )
}

fn full_scope() -> String {
    format!("openid email {CALENDAR_SCOPE}")
}

async fn connection_for(user: &User, calendar_id: Option<&str>) -> laravel::Result<GoogleCalendarConnection> {
    create!(GoogleCalendarConnection::factory() {
        user_id: user.id,
        google_subject: "original-subject",
        google_account_email: "agenda@example.com",
        google_calendar_id: calendar_id,
        refresh_token: crypt::encrypt_string("old-refresh")?,
    })
    .await
}

async fn exported_appointment(user: &User, calendar_id: &str) -> laravel::Result<Appointment> {
    let patient = create!(Patient::factory() { user: user }).await?;

    create!(Appointment::factory() {
        user: user,
        patient: &patient,
        google_calendar_id: calendar_id,
        google_event_id: "visocare-event",
        google_etag: "\"e1\"",
        google_synced_at: laravel::now(),
        google_sync_pending_at: laravel::now(),
        google_needs_review_at: laravel::now(),
    })
    .await
}

fn assert_forgotten(appointment: &Appointment) {
    assert!(appointment.google_calendar_id.is_none());
    assert!(appointment.google_event_id.is_none());
    assert!(appointment.google_etag.is_none());
    assert!(appointment.google_synced_at.is_none());
    assert!(appointment.google_sync_pending_at.is_none());
    assert!(appointment.google_needs_review_at.is_none());
}

#[laravel::test(app = unconfigured)]
async fn the_card_is_hidden_while_google_is_off_and_nothing_is_connected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.available", false)
        .equals("googleCalendar.connection", json!(null));

    Ok(())
}

#[laravel::test(app = configured)]
async fn any_professional_is_offered_the_connection(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.available", true)
        .equals("googleCalendar.connection", json!(null));

    Ok(())
}

#[laravel::test(app = unconfigured)]
async fn a_connection_stays_visible_after_google_is_switched_off(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connection_for(&user, Some("cal@group.calendar.google.com")).await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.available", false)
        .equals("googleCalendar.connection.email", "agenda@example.com")
        .equals("googleCalendar.connection.status", "active")
        .equals("googleCalendar.connection.synced", true);

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_connection_without_a_calendar_is_never_synced(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connection_for(&user, None).await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.connection.synced", false);

    Ok(())
}

#[laravel::test(app = configured)]
async fn connecting_needs_a_fresh_password_confirmation(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings/google-calendar/connect")
        .acting_as(&user)
        .await
        .assert_redirect_to("/settings#google-agenda")
        .assert_session_missing("google_oauth.pending");

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_confirmed_professional_is_sent_to_the_offline_consent(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let response = app
        .get("/settings/google-calendar/connect")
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

    assert_eq!(pending.intent, Intent::Calendar);
    assert_eq!(pending.user_id, Some(user.id));
    assert!(location.contains("scope=openid+email+https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fcalendar.app.created"));
    assert!(location.contains("access_type=offline"));
    assert!(location.contains("prompt=consent+select_account"));
    assert!(location.contains("include_granted_scopes=true"));
    assert!(!location.contains("login_hint"));

    Ok(())
}

#[laravel::test(app = configured)]
async fn the_consent_hints_the_linked_google_account(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(OAuthIdentity::factory() {
        user_id: user.id,
        provider_email: "dra.ana@example.com",
    })
    .await?;

    app.get("/settings/google-calendar/connect")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .await
        .assert_redirect_contains("login_hint=dra.ana%40example.com");

    Ok(())
}

#[laravel::test(app = unconfigured)]
async fn the_connect_route_404s_while_google_is_off(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings/google-calendar/connect")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = configured)]
async fn the_connect_route_404s_for_an_active_connection(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connection_for(&user, Some("cal@group.calendar.google.com")).await?;

    app.get("/settings/google-calendar/connect")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_paused_connection_can_reconnect(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(GoogleCalendarConnection::factory() {
        user_id: user.id,
        status: GoogleCalendarConnectionStatus::Paused,
    })
    .await?;

    app.get("/settings/google-calendar/connect")
        .acting_as(&user)
        .with_session(fresh_confirmation())
        .await
        .assert_redirect_contains("https://accounts.google.com/o/oauth2/auth?");

    Ok(())
}

#[laravel::test(app = configured)]
async fn connecting_creates_a_dedicated_visocare_calendar(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (pending, session) = pending_calendar(&user);
    let http = consent("google-sub-1", &full_scope(), "calendar-refresh")
        .with(
            "calendar/v3/calendars",
            json!({ "id": "abc123@group.calendar.google.com" }),
        )
        .prevent_stray_requests();

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("googleCalendar", "connected")
        .equals("googleCalendar.connection.email", "agenda@example.com")
        .equals("googleCalendar.connection.synced", true);

    let connection = GoogleCalendarConnection::for_user(&user).await?.expect("connected");
    assert_eq!(
        connection.google_calendar_id.as_deref(),
        Some("abc123@group.calendar.google.com")
    );
    assert_eq!(connection.google_subject.as_deref(), Some("google-sub-1"));
    assert_eq!(connection.decrypted_refresh_token()?, "calendar-refresh");
    assert_eq!(connection.decrypted_access_token()?, "calendar-access");
    assert_ne!(connection.refresh_token, "calendar-refresh");
    assert_eq!(connection.scopes(), ["openid", "email", CALENDAR_SCOPE]);
    assert_eq!(connection.status, GoogleCalendarConnectionStatus::Active);

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == CALENDARS_URL
            && request.data()["summary"] == "VisoCare"
            && request.data()["timeZone"] == "America/Sao_Paulo"
            && request.has_header("authorization", "Bearer calendar-access")
    });
    assert_eq!(OAuthIdentity::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = configured)]
async fn the_callback_returns_to_the_card(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (pending, session) = pending_calendar(&user);
    let _http = consent("google-sub-2", &full_scope(), "calendar-refresh").with(
        "calendar/v3/calendars",
        json!({ "id": "cal@group.calendar.google.com" }),
    );

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .await
        .assert_redirect_to("/settings#google-agenda");

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_consent_without_the_calendar_scope_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (pending, session) = pending_calendar(&user);
    let http = consent("google-sub-3", "openid email", "calendar-refresh").prevent_stray_requests();

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .follow_redirects()
        .await
        .assert_inertia()
        .equals(
            "errors.google_calendar",
            "Para sincronizar, permita que o VisoCare gerencie o calendário \"VisoCare\" na tela do Google.",
        );

    assert_eq!(GoogleCalendarConnection::query().count().await?, 0);
    http.assert_not_sent(|request| request.url().contains("calendar/v3"));

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_consent_without_a_refresh_token_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (pending, session) = pending_calendar(&user);
    let http = consent("google-sub-4", &full_scope(), "").prevent_stray_requests();

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .follow_redirects()
        .await
        .assert_inertia()
        .equals("errors.google_calendar", CALENDAR_FAILED_ERROR);

    assert_eq!(GoogleCalendarConnection::query().count().await?, 0);
    http.assert_not_sent(|request| request.url().contains("calendar/v3"));

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_consent_started_by_someone_else_is_refused_before_google(app: Application) -> laravel::Result<()> {
    let initiator = User::factory().create().await?;
    let signed_in = User::factory().create().await?;
    let (pending, session) = pending_calendar(&initiator);
    let http = client::fake();

    app.get(callback_url(&pending.state))
        .acting_as(&signed_in)
        .with_session(session)
        .follow_redirects()
        .await
        .assert_inertia()
        .equals("errors.google_calendar", CALENDAR_FAILED_ERROR);

    http.assert_nothing_sent();
    assert_eq!(GoogleCalendarConnection::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_failed_calendar_creation_revokes_the_new_grant(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (pending, session) = pending_calendar(&user);
    let http = consent("google-sub-5", &full_scope(), "fresh-refresh-token")
        .with("calendar/v3/calendars", 500)
        .with("oauth2.googleapis.com/revoke", json!({}))
        .prevent_stray_requests();

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .follow_redirects()
        .await
        .assert_inertia()
        .equals("errors.google_calendar", CALENDAR_FAILED_ERROR);

    assert_eq!(GoogleCalendarConnection::query().count().await?, 0);
    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == REVOKE_URL
            && request.data()["token"] == "fresh-refresh-token"
    });

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_different_account_that_cannot_see_the_calendar_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let connection = connection_for(&user, Some("existing@group.calendar.google.com")).await?;
    let (pending, session) = pending_calendar(&user);
    let http = consent("different-subject", &full_scope(), "new-refresh")
        .with("calendar/v3/calendars/existing%40group.calendar.google.com", 404)
        .prevent_stray_requests();

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .follow_redirects()
        .await
        .assert_inertia()
        .equals(
            "errors.google_calendar",
            "Esta é uma conta Google diferente da já conectada. Desconecte a agenda atual antes de conectar outra conta.",
        );

    let kept = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    assert_eq!(kept.google_subject.as_deref(), Some("original-subject"));
    assert_eq!(
        kept.google_calendar_id.as_deref(),
        Some("existing@group.calendar.google.com")
    );
    assert_eq!(kept.decrypted_refresh_token()?, "old-refresh");
    http.assert_not_sent(|request| request.method() == Method::POST && request.url() == CALENDARS_URL);

    Ok(())
}

#[laravel::test(app = configured)]
async fn reconnecting_keeps_a_calendar_google_still_has(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let connection = create!(GoogleCalendarConnection::factory() {
        user_id: user.id,
        google_calendar_id: "existing@group.calendar.google.com",
        status: GoogleCalendarConnectionStatus::Paused,
    })
    .await?;
    let (pending, session) = pending_calendar(&user);
    let http = consent("google-sub-6", &full_scope(), "new-refresh-token")
        .with(
            "calendar/v3/calendars/existing%40group.calendar.google.com",
            json!({ "id": "existing@group.calendar.google.com" }),
        )
        .prevent_stray_requests();

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("googleCalendar", "connected");

    let reconnected = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    assert_eq!(
        reconnected.google_calendar_id.as_deref(),
        Some("existing@group.calendar.google.com")
    );
    assert_eq!(reconnected.decrypted_refresh_token()?, "new-refresh-token");
    assert_eq!(reconnected.status, GoogleCalendarConnectionStatus::Active);
    assert_eq!(GoogleCalendarConnection::query().count().await?, 1);
    http.assert_not_sent(|request| request.method() == Method::POST && request.url() == CALENDARS_URL);

    Ok(())
}

#[laravel::test(app = configured)]
async fn reconnecting_after_the_calendar_was_deleted_creates_a_new_one(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let connection = create!(GoogleCalendarConnection::factory() {
        user_id: user.id,
        google_calendar_id: "deleted@group.calendar.google.com",
        status: GoogleCalendarConnectionStatus::CalendarDeleted,
    })
    .await?;
    let appointment = exported_appointment(&user, "deleted@group.calendar.google.com").await?;
    let (pending, session) = pending_calendar(&user);
    let _http = consent("google-sub-7", &full_scope(), "new-refresh-token")
        .with(
            "calendar/v3/calendars",
            json!({ "id": "new@group.calendar.google.com" }),
        )
        .prevent_stray_requests();

    app.get(callback_url(&pending.state))
        .acting_as(&user)
        .with_session(session)
        .await
        .assert_redirect_to("/settings#google-agenda");

    let replaced = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    assert_eq!(
        replaced.google_calendar_id.as_deref(),
        Some("new@group.calendar.google.com")
    );
    assert_eq!(replaced.status, GoogleCalendarConnectionStatus::Active);
    assert_forgotten(&Appointment::find_or_fail(appointment.id).await?);

    Ok(())
}

#[laravel::test(app = configured)]
async fn disconnecting_deletes_the_calendar_revokes_and_keeps_appointments(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connection_for(&user, Some("cal-9@group.calendar.google.com")).await?;
    let appointment = exported_appointment(&user, "cal-9@group.calendar.google.com").await?;
    let http = client::fake()
        .with("calendar/v3/calendars/*", 204)
        .with("oauth2.googleapis.com/revoke", json!({ "success": true }))
        .prevent_stray_requests();

    app.delete("/settings/google-calendar")
        .acting_as(&user)
        .from("/settings")
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Google Agenda desconectada.")
        .equals("googleCalendar.connection", json!(null));

    http.assert_sent(|request| {
        request.method() == Method::DELETE
            && request.url() == "https://www.googleapis.com/calendar/v3/calendars/cal-9%40group.calendar.google.com"
    });
    http.assert_sent(|request| {
        request.method() == Method::POST && request.url() == REVOKE_URL && request.data()["token"] == "old-refresh"
    });
    assert!(GoogleCalendarConnection::for_user(&user).await?.is_none());
    assert_forgotten(&Appointment::find_or_fail(appointment.id).await?);

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_failed_calendar_deletion_changes_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connection_for(&user, Some("cal-500@group.calendar.google.com")).await?;
    let appointment = exported_appointment(&user, "cal-500@group.calendar.google.com").await?;
    let http = client::fake()
        .with("calendar/v3/calendars/*", 500)
        .prevent_stray_requests();

    app.delete("/settings/google-calendar")
        .acting_as(&user)
        .from("/settings")
        .follow_redirects()
        .await
        .assert_inertia()
        .equals(
            "errors.google_calendar_disconnect",
            "Não foi possível apagar o calendário \"VisoCare\" no Google. Tente novamente.",
        )
        .equals("googleCalendar.connection.email", "agenda@example.com");

    http.assert_sent_count(1);
    assert!(GoogleCalendarConnection::for_user(&user).await?.is_some());
    assert_eq!(
        Appointment::find_or_fail(appointment.id)
            .await?
            .google_event_id
            .as_deref(),
        Some("visocare-event")
    );

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_calendar_google_no_longer_has_still_disconnects(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connection_for(&user, Some("cal-404@group.calendar.google.com")).await?;
    let http = client::fake()
        .with("calendar/v3/calendars/*", 404)
        .with("oauth2.googleapis.com/revoke", 500)
        .prevent_stray_requests();

    app.delete("/settings/google-calendar")
        .acting_as(&user)
        .await
        .assert_redirect()
        .assert_session_missing("errors");

    http.assert_sent_count(2);
    assert!(GoogleCalendarConnection::for_user(&user).await?.is_none());

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_revoked_grant_disconnects_locally_only(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(GoogleCalendarConnection::factory() {
        user_id: user.id,
        google_calendar_id: "cal-revoked@group.calendar.google.com",
        access_token_expires_at: laravel::now().minus(1.hours()).timestamp(),
    })
    .await?;
    let http = client::fake()
        .with(
            "www.googleapis.com/oauth2/v4/token",
            client::response().status(400).json(json!({ "error": "invalid_grant" })),
        )
        .prevent_stray_requests();

    app.delete("/settings/google-calendar")
        .acting_as(&user)
        .from("/settings")
        .follow_redirects()
        .await
        .assert_inertia()
        .flash(
            "toast",
            "Google Agenda desconectada. Como o acesso foi revogado, apague o calendário \"VisoCare\" direto no Google Agenda.",
        );

    http.assert_not_sent(|request| request.url().contains("calendar/v3"));
    assert!(GoogleCalendarConnection::for_user(&user).await?.is_none());

    Ok(())
}

#[laravel::test(app = configured)]
async fn disconnecting_the_agenda_never_touches_the_google_login(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(OAuthIdentity::factory() { user_id: user.id }).await?;
    connection_for(&user, Some("cal@group.calendar.google.com")).await?;
    let _http = client::fake();

    app.delete("/settings/google-calendar")
        .acting_as(&user)
        .await
        .assert_redirect();

    assert!(OAuthIdentity::google_for(&user).await?.is_some());
    assert!(User::find_or_fail(user.id).await?.google_auto_link_blocked_at.is_none());

    Ok(())
}

#[laravel::test(app = configured)]
async fn disconnecting_never_touches_another_professional(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connection_for(&user, Some("mine@group.calendar.google.com")).await?;
    let other = User::factory().create().await?;
    connection_for(&other, Some("theirs@group.calendar.google.com")).await?;
    let theirs = exported_appointment(&other, "theirs@group.calendar.google.com").await?;
    let _http = client::fake();

    app.delete("/settings/google-calendar")
        .acting_as(&user)
        .await
        .assert_redirect();

    assert!(GoogleCalendarConnection::for_user(&other).await?.is_some());
    assert_eq!(
        Appointment::find_or_fail(theirs.id).await?.google_event_id.as_deref(),
        Some("visocare-event")
    );

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_deleted_calendar_can_be_recreated(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let connection = create!(GoogleCalendarConnection::factory() {
        user_id: user.id,
        google_calendar_id: "deleted@group.calendar.google.com",
        status: GoogleCalendarConnectionStatus::CalendarDeleted,
    })
    .await?;
    let appointment = exported_appointment(&user, "deleted@group.calendar.google.com").await?;
    let http = client::fake()
        .with(
            "calendar/v3/calendars",
            json!({ "id": "recreated@group.calendar.google.com" }),
        )
        .with("calendar/v3/calendars/*/events*", json!({ "items": [] }))
        .prevent_stray_requests();

    app.post("/settings/google-calendar/recreation")
        .acting_as(&user)
        .from("/settings")
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Calendário \"VisoCare\" recriado no Google.")
        .equals("googleCalendar.connection.status", "active");

    let recreated = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    assert_eq!(
        recreated.google_calendar_id.as_deref(),
        Some("recreated@group.calendar.google.com")
    );
    assert_forgotten(&Appointment::find_or_fail(appointment.id).await?);
    http.assert_sent(|request| request.has_header("authorization", "Bearer access-token"));

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_revoked_grant_cannot_recreate_the_calendar(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(GoogleCalendarConnection::factory() {
        user_id: user.id,
        status: GoogleCalendarConnectionStatus::CalendarDeleted,
        access_token_expires_at: laravel::now().minus(1.hours()).timestamp(),
    })
    .await?;
    let _http = client::fake()
        .with(
            "www.googleapis.com/oauth2/v4/token",
            client::response().status(400).json(json!({ "error": "invalid_grant" })),
        )
        .prevent_stray_requests();

    app.post("/settings/google-calendar/recreation")
        .acting_as(&user)
        .from("/settings")
        .follow_redirects()
        .await
        .assert_inertia()
        .equals(
            "errors.google_calendar",
            "O acesso ao Google foi revogado. Reconecte o Google Agenda.",
        )
        .equals("googleCalendar.connection.status", "paused");

    Ok(())
}
