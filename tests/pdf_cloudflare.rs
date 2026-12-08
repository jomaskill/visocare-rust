use app::models::{Patient, PatientAgreement, PatientAgreementType, ProfessionalCouncil, SignatureEvent, User};
use app::support::browser_rendering::{BrowserRenderingError, OUTBOUND_REQUESTS};
use app::support::chromium::PrintOptions;
use app::support::pdf::{self, Engine, PdfSettings};
use app::support::signatures::professional_terms;
use app::support::storage::DOCUMENTS;
use laravel::http::Method;
use laravel::http::client;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const ENDPOINT: &str = "https://api.cloudflare.com/client/v4/accounts/acc-123/browser-rendering/pdf";
const PDF: &str = "%PDF-1.7 printed by cloudflare";
const SIGNATURE: &str = "data:image/png;base64,YXNzaW5hdHVyYQ==";

fn on_cloudflare() -> Application {
    app::testing::configure()
        .with_envs([
            ("PDF_RENDERER", "cloudflare"),
            ("CLOUDFLARE_ACCOUNT_ID", "acc-123"),
            ("CLOUDFLARE_API_TOKEN", "test-token"),
            ("PDF_RENDER_TIMEOUT", "25"),
        ])
        .create()
}

fn without_a_token() -> Application {
    app::testing::configure()
        .with_envs([
            ("PDF_RENDERER", "cloudflare"),
            ("CLOUDFLARE_ACCOUNT_ID", "acc-123"),
            ("CLOUDFLARE_API_TOKEN", ""),
        ])
        .create()
}

async fn print() -> laravel::Result<Vec<u8>> {
    pdf::html_to_pdf(
        "<!DOCTYPE html><html><head></head><body><p>Olá, VisoCare</p></body></html>",
        &PrintOptions::document("<div class=\"footer\">VISO Care</div>"),
    )
    .await
}

fn cloudflare_error(error: &laravel::Error) -> &BrowserRenderingError {
    error
        .downcast_ref::<BrowserRenderingError>()
        .unwrap_or_else(|| panic!("not a Browser Rendering error: {error}"))
}

#[laravel::test]
async fn chromium_prints_by_default(_app: Application) {
    assert_eq!(
        laravel::config().section::<PdfSettings>().engine().unwrap(),
        Engine::Chromium
    );
}

#[laravel::test(app = on_cloudflare)]
async fn cloudflare_prints_when_it_is_configured(_app: Application) -> laravel::Result<()> {
    assert_eq!(laravel::config().section::<PdfSettings>().engine()?, Engine::Cloudflare);

    let http = client::fake()
        .with(
            "api.cloudflare.com/*",
            client::response().header("content-type", "application/pdf").body(PDF),
        )
        .prevent_stray_requests();

    assert_eq!(print().await?, PDF.as_bytes());

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url().starts_with(ENDPOINT)
            && request.url().contains("cacheTTL=0")
            && request.has_header("authorization", "Bearer test-token")
    });

    let [request] = http.sent().try_into().unwrap();
    let body: Value = request.json()?;

    let html = body["html"].as_str().unwrap();
    assert!(html.contains("<p>Olá, VisoCare</p>"));
    assert!(
        html.contains("@font-face{font-family:'DejaVu Sans'"),
        "the fonts travel with the page"
    );

    assert_eq!(body["setJavaScriptEnabled"], json!(false));
    assert_eq!(body["rejectRequestPattern"], json!([OUTBOUND_REQUESTS]));
    assert!(
        body["rejectResourceTypes"]
            .as_array()
            .unwrap()
            .contains(&json!("script"))
    );

    let options = &body["pdfOptions"];
    assert_eq!(options["width"], json!(format!("{}in", 210.0 / 25.4)));
    assert_eq!(options["height"], json!(format!("{}in", 297.0 / 25.4)));
    assert_eq!(options["margin"]["top"], json!(format!("{}in", 28.0 / 96.0)));
    assert_eq!(options["margin"]["bottom"], json!(format!("{}in", 80.0 / 96.0)));
    assert_eq!(options["margin"]["left"], json!("0in"));
    assert_eq!(options["margin"]["right"], json!("0in"));
    assert_eq!(options["printBackground"], json!(true));
    assert_eq!(options["preferCSSPageSize"], json!(true));
    assert_eq!(options["displayHeaderFooter"], json!(true));
    assert_eq!(options["timeout"], json!(25_000));

    let footer = options["footerTemplate"].as_str().unwrap();
    assert!(footer.ends_with("<div class=\"footer\">VISO Care</div>"));
    assert!(
        footer.contains("font-family:'DejaVu Sans'"),
        "the footer carries its own fonts"
    );
    assert!(options["headerTemplate"].as_str().unwrap().ends_with("<span></span>"));

    Ok(())
}

#[laravel::test(app = on_cloudflare)]
async fn a_rate_limit_is_a_render_error(_app: Application) {
    let _http = client::fake().with(
        "api.cloudflare.com/*",
        client::response()
            .status(429)
            .header("retry-after", "30")
            .json(json!({ "success": false, "errors": [{ "code": 2001, "message": "Rate limit exceeded" }] })),
    );

    let error = print().await.unwrap_err();

    assert!(matches!(
        cloudflare_error(&error),
        BrowserRenderingError::RateLimited { .. }
    ));
    assert!(error.to_string().contains("429, retry after 30s"));
    assert!(error.to_string().contains("Rate limit exceeded (code 2001)"));
}

#[laravel::test(app = on_cloudflare)]
async fn a_rejected_request_names_cloudflares_reason(_app: Application) {
    let _http = client::fake().with(
        "api.cloudflare.com/*",
        client::response()
            .status(400)
            .json(json!({ "success": false, "errors": [{ "code": 5006, "message": "Invalid pdfOptions" }] })),
    );

    let error = print().await.unwrap_err();

    assert!(matches!(
        cloudflare_error(&error),
        BrowserRenderingError::Rejected { status: 400, .. }
    ));
    assert!(error.to_string().contains("Invalid pdfOptions"));
}

#[laravel::test(app = on_cloudflare)]
async fn a_refused_token_points_at_its_permission(_app: Application) {
    let _http = client::fake().with("api.cloudflare.com/*", 403);

    let error = print().await.unwrap_err();

    assert!(matches!(
        cloudflare_error(&error),
        BrowserRenderingError::Unauthorized { status: 403, .. }
    ));
    assert!(error.to_string().contains("Browser Rendering - Edit"));
    assert!(
        !error.to_string().contains("test-token"),
        "the token is never part of a message"
    );
}

#[laravel::test(app = on_cloudflare)]
async fn a_server_error_is_a_render_error(_app: Application) {
    let _http = client::fake().with(
        "api.cloudflare.com/*",
        client::response().status(502).body("Bad gateway"),
    );

    let error = print().await.unwrap_err();

    assert!(matches!(
        cloudflare_error(&error),
        BrowserRenderingError::Failed { status: 502, .. }
    ));
    assert!(error.to_string().contains("Bad gateway"));
}

#[laravel::test(app = on_cloudflare)]
async fn an_answer_that_is_not_a_pdf_is_a_render_error(_app: Application) {
    let _http = client::fake().with(
        "api.cloudflare.com/*",
        json!({ "success": false, "errors": [{ "code": 1000, "message": "Something went wrong" }] }),
    );

    let error = print().await.unwrap_err();

    assert!(matches!(cloudflare_error(&error), BrowserRenderingError::NotPdf(_)));
    assert!(error.to_string().contains("Something went wrong"));
}

#[laravel::test(app = on_cloudflare)]
async fn an_unreachable_cloudflare_is_a_render_error(_app: Application) {
    let _http = client::fake().with("api.cloudflare.com/*", client::failed_connection());

    let error = print().await.unwrap_err();

    assert!(matches!(
        cloudflare_error(&error),
        BrowserRenderingError::Unreachable(_)
    ));
}

#[laravel::test(app = without_a_token)]
async fn missing_credentials_send_nothing(_app: Application) {
    let http = client::fake();

    let error = print().await.unwrap_err();

    assert!(matches!(
        cloudflare_error(&error),
        BrowserRenderingError::MissingCredentials(missing) if missing == &["CLOUDFLARE_API_TOKEN"]
    ));
    http.assert_nothing_sent();
}

#[laravel::test(app = on_cloudflare)]
async fn a_blank_document_prints_through_cloudflare(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("api.cloudflare.com/*", client::response().body(PDF))
        .prevent_stray_requests();
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Souza Lima" }).await?;

    let response = app
        .get(format!("/print/image-authorization/{}", patient.id))
        .acting_as(&user)
        .await;

    response.assert_ok().assert_header("content-type", "application/pdf");
    assert_eq!(response.text(), PDF);
    http.assert_sent(|request| {
        request.json::<Value>().is_ok_and(|body| {
            body["html"]
                .as_str()
                .is_some_and(|html| html.contains("Ana Souza Lima"))
                && body["pdfOptions"]["footerTemplate"].is_string()
        })
    });

    Ok(())
}

#[laravel::test(app = on_cloudflare)]
async fn nothing_is_signed_when_cloudflare_cannot_print(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _http = client::fake().with("api.cloudflare.com/*", 503);
    let user = create!(User::factory() {
        name: "Dra. Emily Souza",
        council: ProfessionalCouncil::Cro,
        council_registration: "MG-069427",
        electronic_terms_accepted_at: laravel::now(),
        electronic_terms_version: professional_terms::CURRENT_VERSION,
    })
    .await?;
    let patient = create!(Patient::factory().challengeable() { user: &user }).await?;

    app.post(format!("/patients/{}/agreements/image-authorization", patient.id))
        .acting_as(&user)
        .form([
            ("identification", "sem_identificacao"),
            ("prazo_tipo", "revogacao"),
            ("signature_data", SIGNATURE),
            ("accepted_electronic_terms", "1"),
            ("identity_attested", "1"),
        ])
        .await
        .assert_invalid_messages(&[("signature_data", "Não foi possível gerar o PDF")]);

    assert!(
        PatientAgreement::current(&patient, PatientAgreementType::ImageAuthorization)
            .await?
            .is_none()
    );
    assert_eq!(SignatureEvent::query().count().await?, 0);

    Ok(())
}
