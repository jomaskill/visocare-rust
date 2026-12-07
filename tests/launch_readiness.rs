use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::testing::prelude::*;

const COMMAND: &str = "landing:check-launch";

/// An application whose public directory holds a fresh build and share
/// image, and whose Chromium is a file in the same scratch directory. Every
/// input the command reads is pinned, so the local `.env` cannot tip a test.
fn ready_with(envs: &[(&str, &str)]) -> Application {
    static NEXT: AtomicUsize = AtomicUsize::new(0);

    let root = std::env::temp_dir().join(format!(
        "landing-check-launch-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(root.join("public/build")).expect("scratch directory");
    std::fs::write(
        root.join("public/build/manifest.json"),
        r#"{
            "resources/js/app.tsx": {"file": "assets/app.js", "isEntry": true},
            "resources/js/pages/Landing.tsx": {"file": "assets/Landing.js", "isDynamicEntry": true}
        }"#,
    )
    .expect("manifest");
    std::fs::write(root.join("public/og-image.jpg"), "").expect("og image");
    std::fs::write(root.join("chromium"), "").expect("chromium stand-in");

    let root_path = root.display().to_string();
    let chromium = root.join("chromium").display().to_string();

    app::testing::configure()
        .with_envs([
            ("APP_BASE_PATH", root_path.as_str()),
            ("APP_URL", "https://visocare.com.br"),
            ("CHROMIUM_PATH", chromium.as_str()),
            ("PUPPETEER_EXECUTABLE_PATH", ""),
            ("TRUSTED_PROXIES", "cloudflare"),
            ("SIGNATURES_REQUIRE_CHALLENGE_DATA", "true"),
            ("SIGNATURES_MINORS_MODE", "guardian"),
            ("R2_BUCKET", "visocare-photos"),
            ("R2_DOCS_BUCKET", "visocare-docs"),
        ])
        .with_envs(envs.iter().copied())
        .create()
}

fn ready() -> Application {
    ready_with(&[])
}

fn missing_chromium() -> Application {
    ready_with(&[("CHROMIUM_PATH", "/nonexistent/chromium")])
}

fn challenge_data_off() -> Application {
    ready_with(&[("SIGNATURES_REQUIRE_CHALLENGE_DATA", "false")])
}

fn mistyped_minors_mode() -> Application {
    ready_with(&[("SIGNATURES_MINORS_MODE", "bloquear")])
}

fn testing_with_production_mistakes() -> Application {
    ready_with(&[
        ("APP_URL", "http://visocare.laravel.cloud"),
        ("TRUSTED_PROXIES", "*"),
        ("R2_BUCKET", ""),
        ("R2_DOCS_BUCKET", ""),
    ])
}

fn public_path(path: &str) -> PathBuf {
    laravel::config().app.public_path(path)
}

fn clean_up() {
    let _ = std::fs::remove_dir_all(&laravel::config().app.base_path);
}

#[laravel::test(app = ready)]
async fn the_baseline_configuration_passes_and_names_its_chromium(app: Application) {
    let chromium = laravel::config().app.base_path.join("chromium");

    app.command(COMMAND)
        .await
        .assert_successful()
        .assert_error_output_contains("Landing pronta para o lançamento.")
        .assert_output_contains(&format!("Chromium para os PDFs: {}", chromium.display()));

    clean_up();
}

#[laravel::test(app = ready)]
async fn a_missing_manifest_fails(app: Application) {
    std::fs::remove_file(public_path("build/manifest.json")).expect("manifest removed");

    app.command(COMMAND)
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("public/build/manifest.json")
        .assert_error_output_contains("rode npm run build");

    clean_up();
}

#[laravel::test(app = ready)]
async fn a_manifest_missing_the_landing_page_fails_and_names_it(app: Application) {
    std::fs::write(
        public_path("build/manifest.json"),
        r#"{"resources/js/app.tsx": {"file": "assets/app.js", "isEntry": true}}"#,
    )
    .expect("manifest rewritten");

    app.command(COMMAND)
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("o manifest do Vite não lista resources/js/pages/Landing.tsx")
        .assert_error_output_missing("resources/js/app.tsx");

    clean_up();
}

#[laravel::test(app = ready)]
async fn a_missing_og_image_fails_and_names_it(app: Application) {
    std::fs::remove_file(public_path("og-image.jpg")).expect("og image removed");

    app.command(COMMAND)
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("public/og-image.jpg não existe");

    clean_up();
}

#[laravel::test(app = missing_chromium)]
async fn a_configured_chromium_that_does_not_exist_fails(app: Application) {
    app.command(COMMAND)
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("o Chromium configurado (/nonexistent/chromium) não existe")
        .assert_output_missing("Chromium para os PDFs");

    clean_up();
}

#[laravel::test(app = challenge_data_off)]
async fn links_without_challenge_data_fail(app: Application) {
    app.command(COMMAND)
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("SIGNATURES_REQUIRE_CHALLENGE_DATA está desligado");

    clean_up();
}

#[laravel::test(app = mistyped_minors_mode)]
async fn an_unknown_minors_mode_fails_and_names_it(app: Application) {
    app.command(COMMAND)
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("SIGNATURES_MINORS_MODE (bloquear)");

    clean_up();
}

// Tests cannot boot as production (`refresh_database` refuses to), so the
// production-only checks are unit tested beside the command...
#[laravel::test(app = testing_with_production_mistakes)]
async fn production_only_settings_are_ignored_elsewhere(app: Application) {
    app.command(COMMAND).await.assert_successful();

    clean_up();
}

#[laravel::test(app = mistyped_minors_mode)]
async fn repeated_runs_report_the_same_problems(app: Application) {
    let first = app.command(COMMAND).await;
    let second = app.command(COMMAND).await;

    assert_eq!(first.exit_code(), 1);
    assert_eq!(second.exit_code(), 1);
    assert_eq!(first.error_output(), second.error_output());

    clean_up();
}
