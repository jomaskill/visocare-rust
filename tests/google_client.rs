use app::models::{GoogleCalendarConnection, GoogleCalendarConnectionStatus};
use app::support::google::oauth::{self, CALENDAR_SCOPE};
use app::support::google::{CalendarError, Intent, PendingAuthorization, calendar};
use laravel::crypt;
use laravel::http::Method;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

const TOKEN_URL: &str = "www.googleapis.com/oauth2/v4/token";

fn configured() -> Application {
    app::testing::configure()
        .with_env("GOOGLE_CLIENT_ID", "test-client-id.apps.googleusercontent.com")
        .with_env("GOOGLE_CLIENT_SECRET", "test-client-secret")
        .with_env("GOOGLE_REDIRECT_URI", "https://viso.test/auth/google/callback")
        .create()
}

#[laravel::test(app = configured)]
async fn a_refresh_returns_the_new_access_token_and_expiry(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        TOKEN_URL,
        json!({
            "access_token": "new-access-token",
            "refresh_token": "rotated-refresh-token",
            "expires_in": 3599,
            "scope": "openid email",
            "token_type": "Bearer",
        }),
    );

    let token = oauth::refresh_access_token("old-refresh-token").await?;

    assert_eq!(token.access_token, "new-access-token");
    assert_eq!(token.expires_in, 3599);
    assert_eq!(token.refresh_token, "rotated-refresh-token");

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.data()["grant_type"] == "refresh_token"
            && request.data()["refresh_token"] == "old-refresh-token"
            && request.data()["client_id"] == "test-client-id.apps.googleusercontent.com"
            && request.data()["client_secret"] == "test-client-secret"
    });

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_refresh_without_a_rotated_token_keeps_the_one_supplied(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        TOKEN_URL,
        json!({ "access_token": "new-access-token", "expires_in": 3599 }),
    );

    let token = oauth::refresh_access_token("old-refresh-token").await?;

    assert_eq!(token.refresh_token, "old-refresh-token");

    Ok(())
}

#[laravel::test(app = configured)]
async fn an_invalid_grant_means_access_was_revoked(_app: Application) {
    let _http = client::fake().with(
        TOKEN_URL,
        client::response().status(400).json(json!({ "error": "invalid_grant" })),
    );

    let error = oauth::refresh_access_token("secret-refresh-token")
        .await
        .expect_err("revoked");

    assert!(matches!(error, CalendarError::AccessRevoked("invalid_grant")));
    assert!(!error.to_string().contains("secret-refresh-token"));
}

#[laravel::test(app = configured)]
async fn any_other_refresh_failure_is_token_refresh_failed(_app: Application) {
    for answer in [
        client::response()
            .status(400)
            .json(json!({ "error": "invalid_request" })),
        client::response().status(500).body("Internal Server Error"),
    ] {
        let _http = client::fake().with(TOKEN_URL, answer);

        let error = oauth::refresh_access_token("secret-refresh-token")
            .await
            .expect_err("failed");

        assert!(matches!(error, CalendarError::RequestFailed("token_refresh_failed")));
    }

    let _http = client::fake().with(TOKEN_URL, client::failed_connection());

    let error = oauth::refresh_access_token("secret-refresh-token")
        .await
        .expect_err("failed");

    assert_eq!(error.reason(), "token_refresh_failed");
}

#[laravel::test(app = configured)]
async fn the_calendar_intent_asks_for_offline_consent_with_a_login_hint(_app: Application) -> laravel::Result<()> {
    let pending = PendingAuthorization::start(Intent::Calendar, Some(1));

    let url = oauth::authorization_url(&pending, Some("dra.ana@example.com"))?;

    assert!(url.contains("redirect_uri=https%3A%2F%2Fviso.test%2Fauth%2Fgoogle%2Fcallback"));
    assert!(url.contains("scope=openid+email+https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fcalendar.app.created"));
    assert!(url.contains("prompt=consent+select_account"));
    assert!(url.contains("access_type=offline"));
    assert!(url.contains("include_granted_scopes=true"));
    assert!(url.contains("login_hint=dra.ana%40example.com"));

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_calendar_grant_needs_the_calendar_scope_and_a_refresh_token(_app: Application) -> laravel::Result<()> {
    let pending = PendingAuthorization::start(Intent::Calendar, Some(1));
    let userinfo = json!({ "sub": "google-sub", "email": "dra.ana@example.com", "email_verified": true });

    let _http = client::fake()
        .with(
            TOKEN_URL,
            json!({ "access_token": "a", "expires_in": 3599, "scope": "openid email" }),
        )
        .with("userinfo*", userinfo.clone());
    let refused = oauth::calendar_grant_from_callback("code", &pending)
        .await
        .expect_err("no scope");
    assert_eq!(refused.reason, "scope_not_granted");

    let scope = format!("openid email {CALENDAR_SCOPE}");
    let _http = client::fake()
        .with(
            TOKEN_URL,
            json!({ "access_token": "a", "expires_in": 3599, "scope": scope }),
        )
        .with("userinfo*", userinfo.clone());
    let refused = oauth::calendar_grant_from_callback("code", &pending)
        .await
        .expect_err("no refresh token");
    assert_eq!(refused.reason, "missing_refresh_token");

    let _http = client::fake()
        .with(
            TOKEN_URL,
            json!({ "access_token": "a", "refresh_token": "r", "expires_in": 3599, "scope": scope }),
        )
        .with("userinfo*", userinfo);
    let grant = oauth::calendar_grant_from_callback("code", &pending).await?;
    assert_eq!(grant.refresh_token, "r");
    assert_eq!(grant.google_subject, "google-sub");
    assert!(grant.granted_scopes.contains(&CALENDAR_SCOPE.to_owned()));

    let login = PendingAuthorization::start(Intent::Login, None);
    let refused = oauth::calendar_grant_from_callback("code", &login)
        .await
        .expect_err("wrong intent");
    assert_eq!(refused.reason, "wrong_intent");

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_fresh_access_token_is_used_without_calling_google(_app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let mut connection = GoogleCalendarConnection::factory().create().await?;

    assert_eq!(connection.fresh_access_token().await?, "access-token");

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = configured)]
async fn an_expiring_access_token_is_refreshed_and_stored(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        TOKEN_URL,
        json!({ "access_token": "new-access-token", "refresh_token": "rotated", "expires_in": 3599 }),
    );
    let mut connection = create!(GoogleCalendarConnection::factory() {
        access_token_expires_at: laravel::now().plus(30.seconds()).timestamp(),
    })
    .await?;

    assert_eq!(connection.fresh_access_token().await?, "new-access-token");

    let stored = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    assert_eq!(stored.decrypted_access_token()?, "new-access-token");
    assert_eq!(stored.decrypted_refresh_token()?, "rotated");
    assert!(stored.access_token_expires_at > laravel::now().plus(59.minutes()).timestamp());
    assert_ne!(stored.access_token, "new-access-token");

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_revoked_grant_pauses_the_connection(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        TOKEN_URL,
        client::response().status(400).json(json!({ "error": "invalid_grant" })),
    );
    let mut connection = create!(GoogleCalendarConnection::factory() {
        access_token_expires_at: laravel::now().minus(1.minutes()).timestamp(),
    })
    .await?;

    let error = connection.fresh_access_token().await.expect_err("revoked");

    assert!(matches!(
        error.downcast_ref::<CalendarError>(),
        Some(CalendarError::AccessRevoked("invalid_grant"))
    ));

    let stored = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    assert_eq!(stored.status, GoogleCalendarConnectionStatus::Paused);
    assert!(stored.status_changed_at.is_some());

    Ok(())
}

#[laravel::test(app = configured)]
async fn tokens_are_stored_the_way_laravel_encrypts_them(_app: Application) -> laravel::Result<()> {
    let connection = GoogleCalendarConnection::factory().create().await?;

    assert_eq!(crypt::decrypt_string(&connection.refresh_token)?, "refresh-token");
    assert_eq!(connection.scopes(), ["openid", "email", CALENDAR_SCOPE]);

    Ok(())
}

#[laravel::test(app = configured)]
async fn calendar_calls_hit_the_v3_api_with_the_access_token(_app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "calendar/v3/calendars/primary%40group/events?*",
            json!({
                "items": [{ "id": "e1" }],
                "nextSyncToken": "sync-2",
            }),
        )
        .with(
            "calendar/v3/calendars/primary%40group/events",
            json!({ "id": "e2", "etag": "\"1\"" }),
        )
        .with("calendar/v3/calendars", json!({ "id": "new-calendar" }))
        .prevent_stray_requests();

    let page = calendar::list_events("token", "primary@group", Some("sync-1"), None).await?;
    assert_eq!(page.events.len(), 1);
    assert_eq!(page.next_sync_token.as_deref(), Some("sync-2"));
    assert!(page.next_page_token.is_none());

    let stored = calendar::insert_event("token", "primary@group", &json!({ "summary": "Retorno" })).await?;
    assert_eq!(stored.id, "e2");

    assert_eq!(
        calendar::create_calendar("token", "VisoCare", "America/Sao_Paulo").await?,
        "new-calendar"
    );

    http.assert_sent(|request| {
        request
            .url()
            .starts_with("https://www.googleapis.com/calendar/v3/calendars/primary%40group/events?")
            && request.url().contains("syncToken=sync-1")
            && !request.url().contains("pageToken")
            && request.has_header("authorization", "Bearer token")
    });
    http.assert_sent(|request| {
        request.method() == Method::POST && request.url() == "https://www.googleapis.com/calendar/v3/calendars"
    });

    Ok(())
}

#[laravel::test(app = configured)]
async fn calendar_failures_carry_a_reason_and_gone_deletes_succeed(_app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with("events/gone-event", 410)
        .with("events/locked-event", 403)
        .with("calendars/missing", 404)
        .with("events", client::response().status(200).json(json!({ "id": "" })));

    calendar::delete_event("token", "cal", "gone-event").await?;
    assert!(!calendar::calendar_exists("token", "missing").await?);

    let error = calendar::delete_event("token", "cal", "locked-event")
        .await
        .expect_err("forbidden");
    assert_eq!(error.reason(), "forbidden");

    let error = calendar::insert_event("token", "cal", &json!({}))
        .await
        .expect_err("malformed");
    assert_eq!(error.reason(), "malformed_response");

    Ok(())
}
