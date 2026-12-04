use app::http::handlers::{landing, privacy, sitemap};
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_sitemap_is_served_as_xml(app: Application) {
    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_header("content-type", "application/xml; charset=UTF-8");
}

#[laravel::test]
async fn the_sitemap_lists_exactly_home_then_privacy(app: Application) -> laravel::Result<()> {
    let response = app.get("/sitemap.xml").await;

    assert_eq!(response.text().matches("<loc>").count(), 2);
    let home = format!("<loc>{}</loc>", route!(landing::show)?);
    let privacy = format!("<loc>{}</loc>", route!(privacy::show)?);

    response.assert_see_in_order(&[home.as_str(), privacy.as_str()]);

    Ok(())
}

#[laravel::test]
async fn the_sitemap_home_url_matches_the_landing_canonical(app: Application) -> laravel::Result<()> {
    let home = route!(landing::show)?;

    app.get("/").await.assert_head().link("canonical", &home);

    app.get("/sitemap.xml")
        .await
        .assert_see_html(&format!("<loc>{home}</loc>"));

    Ok(())
}

#[laravel::test]
async fn the_sitemap_never_lists_a_document_or_signing_url(app: Application) {
    app.get("/sitemap.xml")
        .await
        .assert_dont_see("verificar")
        .assert_dont_see("assinar")
        .assert_dont_see("orcamento")
        .assert_dont_see("convite");
}

#[laravel::test]
async fn the_robots_file_is_served_as_plain_text(app: Application) {
    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_header("content-type", "text/plain; charset=UTF-8");
}

#[laravel::test]
async fn the_robots_file_allows_the_public_pages_and_disallows_the_rest(app: Application) -> laravel::Result<()> {
    let sitemap_line = format!("\nSitemap: {}\n", route!(sitemap::show)?);

    app.get("/robots.txt").await.assert_ok().assert_see_in_order(&[
        "User-agent: *\n",
        "Allow: /$\n",
        "Allow: /privacidade\n",
        "Disallow: /admin\n",
        "Disallow: /patients\n",
        "Disallow: /convite\n",
        "Disallow: /assinar\n",
        "Disallow: /verificar\n",
        "Disallow: /orcamento\n",
        "Disallow: /cdn-cgi/\n",
        &sitemap_line,
    ]);

    Ok(())
}

#[laravel::test]
async fn both_files_are_publicly_cacheable_without_a_session_cookie(app: Application) {
    for path in ["/sitemap.xml", "/robots.txt"] {
        app.get(path)
            .await
            .assert_ok()
            .assert_header_contains("cache-control", "public")
            .assert_header_contains("cache-control", "max-age=3600")
            .assert_header_present("etag")
            .assert_header_missing("set-cookie");
    }
}
