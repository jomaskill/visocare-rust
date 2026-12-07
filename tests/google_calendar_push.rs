use app::actions::{google_calendar, google_calendar_push};
use app::jobs::google_calendar::{
    ExportPendingAppointmentsToGoogle, ReconcileDueGoogleCalendars, ReconcileGoogleCalendar,
    RenewGoogleCalendarChannels, WatchGoogleCalendar,
};
use app::models::{GoogleCalendarConnection, GoogleCalendarConnectionStatus, User};
use app::support::google::oauth::CalendarGrant;
use laravel::crypt;
use laravel::http::Method;
use laravel::http::client::{self, HttpFake};
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

const WEBHOOK: &str = "/webhooks/google-calendar";

fn pushing() -> Application {
    app::testing::configure()
        .with_env("GOOGLE_CLIENT_ID", "test-client-id.apps.googleusercontent.com")
        .with_env("GOOGLE_CLIENT_SECRET", "test-client-secret")
        .with_env("GOOGLE_CALENDAR_PUSH_ENABLED", "true")
        .with_env(
            "GOOGLE_CALENDAR_WEBHOOK_URL",
            "https://visocare.test/webhooks/google-calendar",
        )
        .create()
}

fn insecure_webhook() -> Application {
    app::testing::configure()
        .with_env("GOOGLE_CALENDAR_PUSH_ENABLED", "true")
        .with_env(
            "GOOGLE_CALENDAR_WEBHOOK_URL",
            "http://visocare.test/webhooks/google-calendar",
        )
        .create()
}

fn in_a(days: i64) -> Timestamp {
    laravel::now().plus(days.days()).timestamp()
}

async fn connection(calendar_id: Option<&str>) -> laravel::Result<GoogleCalendarConnection> {
    let user = User::factory().create().await?;

    create!(GoogleCalendarConnection::factory() {
        user_id: user.id,
        google_calendar_id: calendar_id,
    })
    .await
}

async fn watched(channel: &str, token: &str, expires_at: Timestamp) -> laravel::Result<GoogleCalendarConnection> {
    let mut connection = connection(Some("cal-w@group.calendar.google.com")).await?;
    update!(connection {
        channel_id: Some(channel.to_owned()),
        channel_resource_id: Some(format!("{channel}-resource")),
        channel_token: Some(crypt::encrypt_string(token)?),
        channel_expires_at: Some(expires_at),
    })
    .await?;

    Ok(connection)
}

fn google_watches() -> HttpFake {
    client::fake()
        .with(
            "calendar/v3/calendars/*/events/watch",
            json!({ "resourceId": "res-new", "expiration": in_a(7).as_millisecond().to_string() }),
        )
        .with("calendar/v3/channels/stop", 204)
        .prevent_stray_requests()
}

fn ping(app: &Application, channel: &str, token: &str, resource: &str, state: &str) -> laravel::testing::TestRequest {
    app.post(WEBHOOK)
        .header("x-goog-channel-id", channel)
        .header("x-goog-channel-token", token)
        .header("x-goog-resource-id", resource)
        .header("x-goog-resource-state", state)
}

#[laravel::test(app = pushing)]
async fn watching_opens_a_channel_whose_pings_queue_one_reconciliation(app: Application) -> laravel::Result<()> {
    let mut connection = connection(Some("cal-w@group.calendar.google.com")).await?;
    let http = google_watches();

    assert!(google_calendar_push::start_watch(&mut connection).await?);

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        let body = request.data();

        request.method() == Method::POST
            && request
                .url()
                .ends_with("calendars/cal-w%40group.calendar.google.com/events/watch")
            && body["type"] == "web_hook"
            && body["address"] == "https://visocare.test/webhooks/google-calendar"
            && body["token"].as_str().is_some_and(|token| token.len() == 64)
            && body["params"]["ttl"] == "604800"
    });

    let connection = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    let channel_id = connection.channel_id.clone().expect("a channel");
    let token = connection.decrypted_channel_token()?.expect("a channel token");
    assert_eq!(token.len(), 64);
    assert_ne!(connection.channel_token.as_deref(), Some(token.as_str()));
    assert_eq!(connection.channel_resource_id.as_deref(), Some("res-new"));
    assert!(connection.channel_expires_at.is_some_and(|expires| expires > in_a(6)));

    let queue = queue::fake();

    ping(&app, &channel_id, &token, "res-new", "exists")
        .await
        .assert_no_content();

    queue.assert_pushed_times::<ReconcileGoogleCalendar>(1);
    queue.assert_pushed_where::<ReconcileGoogleCalendar>(|job| job.connection_id == connection.id);
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = pushing)]
async fn a_wrong_channel_token_is_refused(app: Application) -> laravel::Result<()> {
    watched("channel-a", "right-token", in_a(3)).await?;
    let queue = queue::fake();

    ping(&app, "channel-a", "wrong-token", "channel-a-resource", "exists")
        .await
        .assert_forbidden();

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test(app = pushing)]
async fn the_right_token_for_another_resource_is_refused(app: Application) -> laravel::Result<()> {
    watched("channel-a", "right-token", in_a(3)).await?;
    let queue = queue::fake();

    ping(&app, "channel-a", "right-token", "another-resource", "exists")
        .await
        .assert_forbidden();

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test(app = pushing)]
async fn an_unknown_channel_is_acknowledged_and_ignored(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();

    ping(&app, "nobody", "token", "resource", "exists")
        .await
        .assert_no_content();

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test(app = pushing)]
async fn the_sync_handshake_queues_nothing(app: Application) -> laravel::Result<()> {
    watched("channel-a", "right-token", in_a(3)).await?;
    let queue = queue::fake();

    ping(&app, "channel-a", "right-token", "channel-a-resource", "sync")
        .await
        .assert_no_content();

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test(app = pushing)]
async fn a_paused_or_deleted_calendar_queues_nothing(app: Application) -> laravel::Result<()> {
    for status in [
        GoogleCalendarConnectionStatus::Paused,
        GoogleCalendarConnectionStatus::CalendarDeleted,
    ] {
        let mut connection = watched(&format!("channel-{status:?}"), "token", in_a(3)).await?;
        update!(connection { status: status }).await?;
    }
    let queue = queue::fake();

    for status in ["Paused", "CalendarDeleted"] {
        let channel = format!("channel-{status}");

        ping(&app, &channel, "token", &format!("{channel}-resource"), "exists")
            .await
            .assert_no_content();
    }

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test(app = pushing)]
async fn a_ping_missing_a_header_is_malformed(app: Application) -> laravel::Result<()> {
    watched("channel-a", "right-token", in_a(3)).await?;
    let queue = queue::fake();
    let headers = [
        ("x-goog-channel-id", "channel-a"),
        ("x-goog-channel-token", "right-token"),
        ("x-goog-resource-id", "channel-a-resource"),
        ("x-goog-resource-state", "exists"),
    ];

    for missing in headers.map(|(name, _)| name) {
        let mut request = app.post(WEBHOOK);
        for (name, value) in headers.iter().filter(|(name, _)| *name != missing) {
            request = request.header(name, value);
        }

        request.await.assert_status(400);
    }

    ping(&app, "channel-a", "", "channel-a-resource", "exists")
        .await
        .assert_status(400);

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test(app = pushing)]
async fn a_not_exists_ping_queues_a_reconciliation_of_that_calendar_only(app: Application) -> laravel::Result<()> {
    let mine = watched("channel-a", "token-a", in_a(3)).await?;
    watched("channel-b", "token-b", in_a(3)).await?;
    let queue = queue::fake();

    ping(&app, "channel-a", "token-a", "channel-a-resource", "not_exists")
        .await
        .assert_no_content();

    queue.assert_pushed_times::<ReconcileGoogleCalendar>(1);
    queue.assert_pushed_where::<ReconcileGoogleCalendar>(|job| job.connection_id == mine.id);

    Ok(())
}

#[laravel::test(app = pushing)]
async fn the_webhook_needs_no_csrf_token_and_calls_no_one(app: Application) -> laravel::Result<()> {
    watched("channel-a", "token-a", in_a(3)).await?;
    let _queue = queue::fake();
    let http = client::fake();

    ping(&app, "channel-a", "token-a", "channel-a-resource", "exists")
        .await
        .assert_no_content();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = pushing)]
async fn the_121st_ping_in_a_minute_from_one_address_is_throttled(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();

    for attempt in 0..120 {
        ping(&app, &format!("unknown-{attempt}"), "token", "resource", "exists")
            .await
            .assert_no_content();
    }

    ping(&app, "yet-another", "token", "resource", "exists")
        .await
        .assert_status(429);

    Ok(())
}

#[laravel::test(app = pushing)]
async fn rewatching_opens_the_new_channel_before_closing_the_old_one(_app: Application) -> laravel::Result<()> {
    let mut connection = watched("old-channel", "old-token", in_a(0)).await?;
    let http = google_watches();

    google_calendar_push::start_watch(&mut connection).await?;

    let sent = http.sent();
    assert_eq!(sent.len(), 2);
    assert!(sent[0].url().ends_with("/events/watch"));
    assert!(sent[1].url().ends_with("/channels/stop"));
    assert_eq!(
        sent[1].data(),
        json!({ "id": "old-channel", "resourceId": "old-channel-resource" })
    );

    let connection = GoogleCalendarConnection::find_or_fail(connection.id).await?;
    assert_ne!(connection.channel_id.as_deref(), Some("old-channel"));
    assert_eq!(connection.channel_resource_id.as_deref(), Some("res-new"));

    Ok(())
}

#[laravel::test(app = pushing)]
async fn a_failed_stop_of_the_old_channel_is_ignored(_app: Application) -> laravel::Result<()> {
    let mut connection = watched("old-channel", "old-token", in_a(0)).await?;
    let _http = client::fake()
        .with(
            "calendar/v3/calendars/*/events/watch",
            json!({ "resourceId": "res-new", "expiration": in_a(7).as_millisecond().to_string() }),
        )
        .with("calendar/v3/channels/stop", 500);

    assert!(google_calendar_push::start_watch(&mut connection).await?);
    assert_eq!(
        GoogleCalendarConnection::find_or_fail(connection.id)
            .await?
            .channel_resource_id
            .as_deref(),
        Some("res-new")
    );

    Ok(())
}

#[laravel::test]
async fn nothing_is_watched_while_push_is_off(_app: Application) -> laravel::Result<()> {
    let mut connection = connection(Some("cal-w@group.calendar.google.com")).await?;
    let http = client::fake().prevent_stray_requests();

    assert!(!google_calendar_push::start_watch(&mut connection).await?);
    assert_eq!(google_calendar_push::renew_expiring_channels().await?, 0);

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = insecure_webhook)]
async fn nothing_is_watched_without_an_https_webhook(_app: Application) -> laravel::Result<()> {
    let mut connection = connection(Some("cal-w@group.calendar.google.com")).await?;
    let http = client::fake().prevent_stray_requests();

    assert!(!google_calendar_push::start_watch(&mut connection).await?);

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = pushing)]
async fn renewal_rewatches_expiring_and_missing_channels_only(app: Application) -> laravel::Result<()> {
    let expiring = watched("expiring", "token", laravel::now().plus(2.hours()).timestamp()).await?;
    let missing = connection(Some("cal-none@group.calendar.google.com")).await?;
    let far = watched("far", "token", in_a(3)).await?;
    let mut paused = watched("paused", "token", laravel::now().plus(2.hours()).timestamp()).await?;
    update!(paused {
        status: GoogleCalendarConnectionStatus::Paused
    })
    .await?;
    let calendarless = connection(None).await?;
    let http = google_watches();

    app.job(RenewGoogleCalendarChannels).await.assert_succeeded();

    http.assert_sent_count(3);
    let channel = |connection: &GoogleCalendarConnection| {
        let id = connection.id;
        async move { Ok::<_, laravel::Error>(GoogleCalendarConnection::find_or_fail(id).await?.channel_id) }
    };
    assert_ne!(channel(&expiring).await?.as_deref(), Some("expiring"));
    assert!(channel(&missing).await?.is_some());
    assert_eq!(channel(&far).await?.as_deref(), Some("far"));
    assert_eq!(channel(&paused).await?.as_deref(), Some("paused"));
    assert!(channel(&calendarless).await?.is_none());

    Ok(())
}

#[laravel::test(app = pushing)]
async fn one_failed_renewal_does_not_stop_the_others(_app: Application) -> laravel::Result<()> {
    let failing = connection(Some("failing@group.calendar.google.com")).await?;
    let working = connection(Some("working@group.calendar.google.com")).await?;
    let _http = client::fake().with("calendar/v3/calendars/failing*", 500).with(
        "calendar/v3/calendars/*/events/watch",
        json!({ "resourceId": "res-new", "expiration": in_a(7).as_millisecond().to_string() }),
    );

    assert_eq!(google_calendar_push::renew_expiring_channels().await?, 1);
    assert!(
        GoogleCalendarConnection::find_or_fail(failing.id)
            .await?
            .channel_id
            .is_none()
    );
    assert!(
        GoogleCalendarConnection::find_or_fail(working.id)
            .await?
            .channel_id
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn the_sweep_reconciles_calendars_that_are_due(app: Application) -> laravel::Result<()> {
    let ago = |minutes: i64| Some(laravel::now().minus(minutes.minutes()).timestamp());
    let synced = async |last_synced_at: Option<Timestamp>, channel_expires_at: Option<Timestamp>| {
        let mut connection = connection(Some("cal-d@group.calendar.google.com")).await?;
        update!(connection {
            last_synced_at: last_synced_at,
            channel_expires_at: channel_expires_at,
        })
        .await?;

        Ok::<_, laravel::Error>(connection.id)
    };

    let recent_without_channel = synced(Some(laravel::now().minus(30.seconds()).timestamp()), None).await?;
    let stale_without_channel = synced(ago(2), None).await?;
    let lapsed_channel = synced(ago(2), Some(laravel::now().minus(1.minutes()).timestamp())).await?;
    let recent_with_channel = synced(ago(5), Some(in_a(3))).await?;
    let stale_with_channel = synced(ago(16), Some(in_a(3))).await?;
    let never_synced = synced(None, Some(in_a(3))).await?;
    let mut paused = connection(Some("cal-p@group.calendar.google.com")).await?;
    update!(paused {
        status: GoogleCalendarConnectionStatus::Paused
    })
    .await?;
    let mut deleted = connection(Some("cal-x@group.calendar.google.com")).await?;
    update!(deleted {
        status: GoogleCalendarConnectionStatus::CalendarDeleted
    })
    .await?;
    connection(None).await?;
    let queue = queue::fake();

    app.job(ReconcileDueGoogleCalendars).await.assert_succeeded();

    let due = [stale_without_channel, lapsed_channel, stale_with_channel, never_synced];
    queue.assert_pushed_times::<ReconcileGoogleCalendar>(due.len());
    queue.assert_pushed_times::<ExportPendingAppointmentsToGoogle>(due.len());
    for id in due {
        queue.assert_pushed_where::<ReconcileGoogleCalendar>(|job| job.connection_id == id);
        queue.assert_pushed_where::<ExportPendingAppointmentsToGoogle>(|job| job.connection_id == id);
    }
    for id in [recent_without_channel, recent_with_channel, paused.id, deleted.id] {
        queue.assert_not_pushed_where::<ReconcileGoogleCalendar>(|job| job.connection_id == id);
    }

    Ok(())
}

fn grant() -> CalendarGrant {
    CalendarGrant {
        access_token: "access-token".to_owned(),
        refresh_token: "refresh-token".to_owned(),
        expires_in: 3600,
        granted_scopes: vec!["openid".to_owned()],
        google_subject: "123456789012345".to_owned(),
        google_account_email: Some("agenda@example.com".to_owned()),
    }
}

#[laravel::test(app = pushing)]
async fn connecting_with_push_on_queues_the_export_a_channel_and_a_reconciliation(
    _app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let _http = client::fake().with(
        "calendar/v3/calendars",
        json!({ "id": "new@group.calendar.google.com" }),
    );
    let queue = queue::fake();

    let connection = google_calendar::connect(&user, &grant()).await?;

    queue.assert_pushed_where::<ExportPendingAppointmentsToGoogle>(|job| job.connection_id == connection.id);
    queue.assert_pushed_where::<WatchGoogleCalendar>(|job| job.connection_id == connection.id);
    queue.assert_pushed_where::<ReconcileGoogleCalendar>(|job| job.connection_id == connection.id);

    Ok(())
}

#[laravel::test]
async fn connecting_with_push_off_queues_only_the_export(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let _http = client::fake().with(
        "calendar/v3/calendars",
        json!({ "id": "new@group.calendar.google.com" }),
    );
    let queue = queue::fake();

    google_calendar::connect(&user, &grant()).await?;

    queue.assert_pushed_times::<ExportPendingAppointmentsToGoogle>(1);
    queue.assert_not_pushed::<WatchGoogleCalendar>();
    queue.assert_not_pushed::<ReconcileGoogleCalendar>();

    Ok(())
}

#[laravel::test]
async fn replacing_the_calendar_queues_the_export_and_a_reconciliation(_app: Application) -> laravel::Result<()> {
    let mut connection = connection(Some("old@group.calendar.google.com")).await?;
    let _http = client::fake().with(
        "calendar/v3/calendars",
        json!({ "id": "new@group.calendar.google.com" }),
    );
    let queue = queue::fake();

    google_calendar::replace_calendar(&mut connection, "access-token").await?;

    queue.assert_pushed_times::<ExportPendingAppointmentsToGoogle>(1);
    queue.assert_pushed_times::<ReconcileGoogleCalendar>(1);
    queue.assert_not_pushed::<WatchGoogleCalendar>();

    Ok(())
}
