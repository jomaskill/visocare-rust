use laravel::testing::prelude::*;

const COMMAND: &str = "signatures:doctor";

/// A wildcard proxy and a local archive disk are pinned on purpose: outside
/// production the command must not report them.
fn configured_with(require_challenge_data: &str) -> Application {
    app::testing::configure()
        .with_envs([
            ("SIGNATURES_REQUIRE_CHALLENGE_DATA", require_challenge_data),
            ("TRUSTED_PROXIES", "*"),
            ("R2_DOCS_BUCKET", ""),
        ])
        .create()
}

fn challenge_data_on() -> Application {
    configured_with("true")
}

fn challenge_data_off() -> Application {
    configured_with("false")
}

// Tests cannot boot as production, so the disk and proxy checks are unit
// tested beside the command.
#[laravel::test(app = challenge_data_on)]
async fn a_sound_configuration_reports_no_pending_items(app: Application) {
    app.command(COMMAND)
        .await
        .assert_successful()
        .assert_error_output_contains("Configuração de assinaturas sem pendências.");
}

#[laravel::test(app = challenge_data_off)]
async fn links_without_challenge_data_fail(app: Application) {
    app.command(COMMAND)
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("• SIGNATURES_REQUIRE_CHALLENGE_DATA está desligado")
        .assert_error_output_missing("TRUSTED_PROXIES")
        .assert_error_output_missing("disco");
}
