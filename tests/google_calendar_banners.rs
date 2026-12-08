use app::models::{GoogleCalendarConnection, GoogleCalendarConnectionStatus, User};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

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

async fn connected(status: GoogleCalendarConnectionStatus) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    create!(GoogleCalendarConnection::factory() {
        user_id: user.id,
        google_calendar_id: "cal@group.calendar.google.com",
        status: status,
    })
    .await?;

    Ok(user)
}

#[laravel::test(app = configured)]
async fn inicio_warns_while_sync_is_paused(app: Application) -> laravel::Result<()> {
    let user = connected(GoogleCalendarConnectionStatus::Paused).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.banner", "paused")
        .equals("googleCalendar.canConnect", true)
        .equals("googleCalendar.passwordConfirmed", false);

    Ok(())
}

#[laravel::test(app = configured)]
async fn inicio_warns_when_the_calendar_was_deleted_at_google(app: Application) -> laravel::Result<()> {
    let user = connected(GoogleCalendarConnectionStatus::CalendarDeleted).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.banner", "calendar_deleted")
        .equals("googleCalendar.canConnect", true);

    Ok(())
}

#[laravel::test(app = unconfigured)]
async fn the_warning_stays_without_its_fix_while_google_is_off(app: Application) -> laravel::Result<()> {
    let user = connected(GoogleCalendarConnectionStatus::CalendarDeleted).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.banner", "calendar_deleted")
        .equals("googleCalendar.canConnect", false);

    Ok(())
}

#[laravel::test(app = configured)]
async fn a_healthy_connection_shows_no_banner(app: Application) -> laravel::Result<()> {
    let user = connected(GoogleCalendarConnectionStatus::Active).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.banner", json!(null));

    app.get("/agenda")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.banner", json!(null));

    Ok(())
}

#[laravel::test(app = configured)]
async fn the_agenda_prompts_a_professional_who_never_connected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/agenda")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.banner", "connect");

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.banner", json!(null));

    Ok(())
}

#[laravel::test(app = configured)]
async fn the_agenda_prompt_is_gone_once_a_connection_exists(app: Application) -> laravel::Result<()> {
    let user = connected(GoogleCalendarConnectionStatus::Paused).await?;

    app.get("/agenda")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.banner", json!(null));

    Ok(())
}

#[laravel::test(app = unconfigured)]
async fn the_agenda_never_prompts_while_google_is_off(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/agenda")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.banner", json!(null));

    Ok(())
}

#[laravel::test(app = configured)]
async fn recreating_from_inicio_returns_to_the_same_day(app: Application) -> laravel::Result<()> {
    let user = connected(GoogleCalendarConnectionStatus::CalendarDeleted).await?;
    let _http = client::fake()
        .with(
            "calendar/v3/calendars",
            json!({ "id": "recreated@group.calendar.google.com" }),
        )
        .with("calendar/v3/calendars/*/events*", json!({ "items": [] }))
        .prevent_stray_requests();

    app.post("/settings/google-calendar/recreation")
        .acting_as(&user)
        .from("/inicio?dia=2")
        .await
        .assert_redirect_to("/inicio?dia=2");

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("googleCalendar.banner", json!(null));

    Ok(())
}
