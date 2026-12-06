use app::models::User;
use laravel::testing::prelude::*;

fn on_cloud() -> Application {
    app::testing::configure().with_env("LARAVEL_CLOUD", "true").create()
}

fn on_cloud_behind_a_balancer() -> Application {
    app::testing::configure()
        .with_env("LARAVEL_CLOUD", "true")
        .with_env("TRUSTED_PROXIES", "cloudflare,10.0.0.0/8")
        .create()
}

fn on_cloud_with_a_typo() -> Application {
    app::testing::configure()
        .with_env("LARAVEL_CLOUD", "true")
        .with_env("TRUSTED_PROXIES", "cloudflare,not-a-network")
        .create()
}

/// Accepting the terms writes `request.ip()` onto the user as evidence.
async fn recorded_ip(app: &Application, peer: [u8; 4], forwarded_for: &str) -> laravel::Result<Option<String>> {
    let user = User::factory().create().await?;

    app.post("/settings/electronic-terms")
        .acting_as(&user)
        .with_ip(peer)
        .header("x-forwarded-for", forwarded_for)
        .form([("accepted", "1")])
        .await
        .assert_redirect();

    Ok(User::find_or_fail(user.id).await?.electronic_terms_ip)
}

#[laravel::test(app = on_cloud)]
async fn a_client_cannot_forge_its_ip_on_laravel_cloud(app: Application) -> laravel::Result<()> {
    let ip = recorded_ip(&app, [203, 0, 113, 7], "198.51.100.66").await?;

    assert_eq!(ip.as_deref(), Some("203.0.113.7"));

    Ok(())
}

#[laravel::test(app = on_cloud)]
async fn cloudflare_is_trusted_by_default(app: Application) -> laravel::Result<()> {
    let ip = recorded_ip(&app, [172, 64, 1, 1], "198.51.100.7").await?;

    assert_eq!(ip.as_deref(), Some("198.51.100.7"));

    Ok(())
}

#[laravel::test(app = on_cloud_behind_a_balancer)]
async fn the_client_is_the_nearest_untrusted_hop(app: Application) -> laravel::Result<()> {
    // A forged entry first, then the address Cloudflare appended, then the
    // balancer's own hop to Cloudflare.
    let ip = recorded_ip(&app, [10, 1, 2, 3], "6.6.6.6, 198.51.100.7, 172.64.1.1").await?;

    assert_eq!(ip.as_deref(), Some("198.51.100.7"));

    Ok(())
}

#[laravel::test(app = on_cloud_with_a_typo)]
async fn an_invalid_setting_trusts_nothing(app: Application) -> laravel::Result<()> {
    let ip = recorded_ip(&app, [172, 64, 1, 1], "198.51.100.66").await?;

    assert_eq!(ip.as_deref(), Some("172.64.1.1"));

    Ok(())
}
