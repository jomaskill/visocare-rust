use laravel::testing::prelude::*;

#[laravel::test]
async fn the_sitemap_is_served_as_xml(app: Application) {
    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_header("content-type", "application/xml; charset=UTF-8");
}

#[laravel::test]
async fn the_sitemap_lists_exactly_home_then_privacy(app: Application) {
    let response = app.get("/sitemap.xml").await;

    assert_eq!(response.text().matches("<loc>").count(), 2);
    response.assert_see_in_order(&["<loc>http://localhost</loc>", "<loc>http://localhost/privacidade</loc>"]);
}

#[laravel::test]
async fn the_sitemap_home_url_matches_the_landing_canonical(app: Application) {
    app.get("/").await.assert_head().link("canonical", "http://localhost");

    app.get("/sitemap.xml")
        .await
        .assert_see_html("<loc>http://localhost</loc>");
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
async fn the_robots_file_allows_the_public_pages_and_disallows_the_rest(app: Application) {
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
        "\nSitemap: http://localhost/sitemap.xml\n",
    ]);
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
