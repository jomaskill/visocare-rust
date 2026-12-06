use app::models::User;
use laravel::testing::prelude::*;

fn off_cloud() -> Application {
    app::testing::configure().with_env("LARAVEL_CLOUD", "false").create()
}

fn on_cloud() -> Application {
    app::testing::configure().with_env("LARAVEL_CLOUD", "true").create()
}

#[laravel::test(app = off_cloud)]
async fn a_guest_is_sent_to_login(app: Application) {
    app.get("/admin/rede").await.assert_redirect_to("/login");
}

#[laravel::test(app = off_cloud)]
async fn a_professional_is_forbidden(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/admin/rede").acting_as(&user).await.assert_status(403);

    Ok(())
}

#[laravel::test(app = off_cloud)]
async fn an_admin_whose_ip_matches_cloudflares_sees_coincide(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.get("/admin/rede")
        .acting_as(&admin)
        .with_ip([198, 51, 100, 7])
        .header("cf-connecting-ip", "198.51.100.7")
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Network")
        .equals("resolvedIp", "198.51.100.7")
        .equals("cfConnectingIp", "198.51.100.7")
        .equals("remoteAddr", "198.51.100.7")
        .equals("scheme", "http")
        .equals("trustedProxies", "")
        .equals("verdict", "coincide");

    Ok(())
}

#[laravel::test(app = off_cloud)]
async fn an_admin_behind_an_untrusted_hop_sees_divergente(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.get("/admin/rede")
        .acting_as(&admin)
        .with_ip([10, 1, 2, 3])
        .header("x-forwarded-for", "198.51.100.7")
        .header("cf-connecting-ip", "198.51.100.7")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("resolvedIp", "10.1.2.3")
        .equals("remoteAddr", "10.1.2.3")
        .equals("forwardedFor", None::<&str>)
        .equals("verdict", "divergente");

    Ok(())
}

#[laravel::test(app = on_cloud)]
async fn trusting_every_proxy_wins_even_when_the_ips_coincide(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.get("/admin/rede")
        .acting_as(&admin)
        .with_ip([172, 64, 1, 1])
        .header("x-forwarded-for", "198.51.100.7")
        .header("cf-connecting-ip", "198.51.100.7")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("resolvedIp", "198.51.100.7")
        .equals("forwardedFor", "198.51.100.7")
        .equals("remoteAddr", "172.64.1.1")
        .equals("trustedProxies", "*")
        .equals("verdict", "proxy-curinga");

    Ok(())
}

#[laravel::test(app = off_cloud)]
async fn a_request_without_cloudflares_header_says_so(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.get("/admin/rede")
        .acting_as(&admin)
        .with_ip([172, 64, 1, 1])
        .await
        .assert_ok()
        .assert_inertia()
        .equals("cfConnectingIp", None::<&str>)
        .equals("verdict", "sem-cabecalho");

    Ok(())
}

#[laravel::test(app = off_cloud)]
async fn the_page_never_prints_the_app_key(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let key = laravel::config().app.key.clone().expect("an app key in tests");

    app.get("/admin/rede")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_dont_see(&key);

    Ok(())
}
