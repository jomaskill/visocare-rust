use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use laravel::config::Config;
use laravel::config::filesystems::DiskConfig;
use laravel::console::{Console, command};

use crate::config::proxies::TrustedProxies;
use crate::support::browser_rendering::CloudflareSettings;
use crate::support::chromium::{self, ChromiumSettings};
use crate::support::pdf::{Engine, PdfSettings};
use crate::support::privacy;
use crate::support::signing_links::SigningLinkSettings;
use crate::support::signing_page::SigningPageSettings;
use crate::support::storage::{DOCUMENTS, PHOTOS};

const PLACEHOLDER: &str = "[PREENCHER]";

/// The legal facts /privacidade prints, by the constant that holds each.
const PRIVACY_FACTS: [(&str, &str); 4] = [
    ("privacy::CONTROLLER_NAME", privacy::CONTROLLER_NAME),
    ("privacy::CONTROLLER_DOCUMENT", privacy::CONTROLLER_DOCUMENT),
    ("privacy::CONTROLLER_ADDRESS", privacy::CONTROLLER_ADDRESS),
    ("privacy::CONTACT_EMAIL", privacy::CONTACT_EMAIL),
];

/// The entries the landing needs from the Vite manifest: the app bundle and
/// the lazily loaded landing page.
const LANDING_ENTRIES: [&str; 2] = ["resources/js/app.tsx", "resources/js/pages/Landing.tsx"];

/// Verifica se a landing está pronta para o lançamento em produção.
///
/// Catches the launch mistakes that would not fail loudly: a placeholder on
/// /privacidade, a stale build, a share card without an image, a PDF engine
/// that is missing until the first signature, or settings that quietly weaken
/// signature evidence. Read-only: it reads config and a few files on disk, so
/// running it repeatedly or concurrently is always safe.
#[command("landing:check-launch")]
pub async fn check_launch_readiness(console: &mut Console) -> u8 {
    let config = laravel::config();
    let chromium = chromium_binary(&config);

    match config.section::<PdfSettings>().engine() {
        Ok(Engine::Cloudflare) => console.line("PDFs pelo Cloudflare Browser Rendering."),
        Ok(Engine::Chromium) => {
            if let Some(path) = chromium.as_deref().filter(|path| path.is_file()) {
                console.line(format!("Chromium para os PDFs: {}", path.display()));
            }
        }
        Err(_) => {}
    }

    let problems = problems(&config, chromium.as_deref());

    if problems.is_empty() {
        console.info("Landing pronta para o lançamento.");

        return 0;
    }

    for problem in problems {
        console.warn(format!("• {problem}"));
    }

    1
}

fn problems(config: &Config, chromium: Option<&Path>) -> Vec<String> {
    let mut problems = privacy_placeholders(&PRIVACY_FACTS);
    problems.extend(manifest(config));
    problems.extend(og_image(config));
    problems.extend(pdf_engine(
        config.section::<PdfSettings>(),
        config.section::<CloudflareSettings>(),
        chromium,
    ));
    problems.extend(signature_settings(config));

    if config.app.env.is_production() {
        problems.extend(production_url(&config.app.url));
        problems.extend(trusted_proxies(&config.section::<TrustedProxies>().setting));
        problems.extend(storage_disks(&config.filesystems.disks));
    }

    problems
}

fn privacy_placeholders(facts: &[(&str, &str)]) -> Vec<String> {
    facts
        .iter()
        .filter(|(_, value)| value.contains(PLACEHOLDER))
        .map(|(name, _)| {
            format!(
                "{name} ainda carrega o placeholder {PLACEHOLDER}: \
                 defina o valor real em src/support/privacy.rs antes do lançamento."
            )
        })
        .collect()
}

fn manifest(config: &Config) -> Vec<String> {
    let build = config.app.public_path("build");
    let Some(path) = [build.join(".vite/manifest.json"), build.join("manifest.json")]
        .into_iter()
        .find(|path| path.is_file())
    else {
        return vec!["o manifest do Vite (public/build/manifest.json) não existe; rode npm run build.".to_owned()];
    };

    let manifest = std::fs::read_to_string(path)
        .ok()
        .and_then(|contents| serde_json::from_str::<serde_json::Value>(&contents).ok());
    let Some(entries) = manifest.as_ref().and_then(serde_json::Value::as_object) else {
        return vec![
            "o manifest do Vite (public/build/manifest.json) não pôde ser decodificado; rode npm run build.".to_owned(),
        ];
    };

    LANDING_ENTRIES
        .iter()
        .filter(|entry| !entries.contains_key(**entry))
        .map(|entry| format!("o manifest do Vite não lista {entry}; rode npm run build."))
        .collect()
}

fn og_image(config: &Config) -> Option<String> {
    (!config.app.public_path("og-image.jpg").is_file())
        .then(|| "public/og-image.jpg não existe; o compartilhamento da landing ficará sem card de prévia.".to_owned())
}

/// The binary a print would launch. Only located, never started.
fn chromium_binary(config: &Config) -> Option<PathBuf> {
    chromium::executable(config.section::<ChromiumSettings>())
}

/// Chromium must be on the host unless Cloudflare prints, and then its
/// account and token must be set instead.
fn pdf_engine(pdf: &PdfSettings, cloudflare: &CloudflareSettings, chromium: Option<&Path>) -> Option<String> {
    match pdf.engine() {
        Ok(Engine::Chromium) => chromium_problem(chromium),
        Ok(Engine::Cloudflare) => cloudflare_problem(cloudflare),
        Err(_) => Some(format!(
            "PDF_RENDERER ({}) não é chromium nem cloudflare; nenhum PDF assinado será gerado.",
            pdf.renderer
        )),
    }
}

fn cloudflare_problem(cloudflare: &CloudflareSettings) -> Option<String> {
    let missing = cloudflare.missing();

    (!missing.is_empty()).then(|| {
        format!(
            "PDF_RENDERER=cloudflare, mas {} não está definido; nenhum PDF assinado será gerado. \
             O token precisa da permissão Browser Rendering - Edit.",
            missing.join(" e ")
        )
    })
}

fn chromium_problem(chromium: Option<&Path>) -> Option<String> {
    match chromium {
        None => Some(
            "nenhum Chromium ou Chrome foi encontrado para gerar os PDFs assinados; \
             instale um ou defina CHROMIUM_PATH."
                .to_owned(),
        ),
        Some(path) if !path.is_file() => Some(format!(
            "o Chromium configurado ({}) não existe; corrija CHROMIUM_PATH ou PUPPETEER_EXECUTABLE_PATH, \
             senão nenhum PDF assinado será gerado.",
            path.display()
        )),
        Some(_) => None,
    }
}

fn signature_settings(config: &Config) -> Vec<String> {
    let mut problems = Vec::new();

    if !config.section::<SigningLinkSettings>().require_challenge_data {
        problems.push(
            "SIGNATURES_REQUIRE_CHALLENGE_DATA está desligado: links podem ser enviados a pacientes \
             sem CPF e data de nascimento no cadastro, e essas assinaturas provam apenas a posse do link."
                .to_owned(),
        );
    }

    let minors_mode = &config.section::<SigningPageSettings>().minors_mode;

    if !matches!(minors_mode.as_str(), "guardian" | "block") {
        problems.push(format!(
            "SIGNATURES_MINORS_MODE ({minors_mode}) não é guardian nem block; \
             o valor é tratado como guardian sem aviso."
        ));
    }

    problems
}

fn production_url(url: &str) -> Vec<String> {
    let mut problems = Vec::new();

    if !url.starts_with("https://") {
        problems.push(format!(
            "APP_URL ({url}) não usa https; configure o domínio com https na Laravel Cloud."
        ));
    }

    if host(url).ends_with("laravel.cloud") {
        problems.push(format!(
            "APP_URL ({url}) ainda aponta para um host *.laravel.cloud, que a Laravel Cloud marca \
             X-Robots-Tag: noindex; configure o domínio próprio em APP_URL antes do lançamento."
        ));
    }

    problems
}

fn host(url: &str) -> &str {
    let authority = url
        .split_once("://")
        .map_or("", |(_, rest)| rest)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();

    host.split(':').next().unwrap_or_default()
}

fn trusted_proxies(setting: &str) -> Option<String> {
    match setting.trim() {
        "*" => Some(
            "TRUSTED_PROXIES=* confia em qualquer X-Forwarded-For: quem assina escolheria o próprio IP \
             registrado como evidência."
                .to_owned(),
        ),
        "" => Some(
            "TRUSTED_PROXIES está vazio: nenhum proxy é confiável, e o IP registrado em cada assinatura \
             passa a ser o do proxy, não o de quem assina."
                .to_owned(),
        ),
        _ => None,
    }
}

fn storage_disks(disks: &BTreeMap<String, DiskConfig>) -> Vec<String> {
    let mut problems = Vec::new();

    if matches!(disks.get(DOCUMENTS), Some(DiskConfig::Local(_))) {
        problems.push(format!(
            "o disco de documentos assinados [{DOCUMENTS}] é local: os PDFs ficam no servidor, sem a \
             durabilidade que a prova de integridade pressupõe. Configure R2_DOCS_BUCKET."
        ));
    }

    if matches!(disks.get(PHOTOS), Some(DiskConfig::Local(_))) {
        problems.push(format!(
            "o disco de fotos [{PHOTOS}] é local: as fotos dos procedimentos se perdem a cada deploy. \
             Configure R2_BUCKET."
        ));
    }

    problems
}

#[cfg(test)]
mod tests {
    use laravel::config::filesystems::{LocalDisk, S3Disk};

    use super::*;

    #[test]
    fn a_placeholder_names_the_fact_that_carries_it() {
        let problems = privacy_placeholders(&[
            ("privacy::CONTROLLER_NAME", "Clínica [PREENCHER]"),
            ("privacy::CONTACT_EMAIL", "privacidade@example.com"),
        ]);

        assert_eq!(problems.len(), 1);
        assert!(problems[0].starts_with("privacy::CONTROLLER_NAME ainda carrega o placeholder [PREENCHER]"));
    }

    #[test]
    fn the_published_privacy_facts_carry_no_placeholder() {
        assert!(privacy_placeholders(&PRIVACY_FACTS).is_empty());
    }

    #[test]
    fn the_host_is_read_from_the_url() {
        assert_eq!(host("https://visocare.laravel.cloud"), "visocare.laravel.cloud");
        assert_eq!(host("https://user@visocare.com.br:8443/path?q"), "visocare.com.br");
        assert_eq!(host("visocare.com.br"), "");
    }

    #[test]
    fn an_https_url_on_its_own_domain_passes() {
        assert!(production_url("https://visocare.com.br").is_empty());
    }

    #[test]
    fn a_laravel_cloud_host_fails_and_names_it() {
        let problems = production_url("https://visocare.laravel.cloud");

        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("*.laravel.cloud"));
    }

    #[test]
    fn a_non_https_url_fails_and_names_https() {
        let problems = production_url("http://example.test");

        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("não usa https"));
    }

    #[test]
    fn named_proxies_pass_and_a_wildcard_or_nothing_fails() {
        assert_eq!(trusted_proxies("cloudflare"), None);
        assert!(trusted_proxies(" * ").is_some_and(|problem| problem.starts_with("TRUSTED_PROXIES=*")));
        assert!(trusted_proxies("").is_some_and(|problem| problem.starts_with("TRUSTED_PROXIES está vazio")));
    }

    fn renderer(name: &str) -> PdfSettings {
        PdfSettings {
            renderer: name.to_owned(),
        }
    }

    fn cloudflare(account_id: Option<&str>, api_token: Option<&str>) -> CloudflareSettings {
        CloudflareSettings {
            account_id: account_id.map(str::to_owned),
            api_token: api_token.map(str::to_owned),
        }
    }

    #[test]
    fn cloudflare_needs_its_credentials_and_no_chromium() {
        let configured = cloudflare(Some("abc123"), Some("token"));

        assert_eq!(pdf_engine(&renderer("cloudflare"), &configured, None), None);

        let problem = pdf_engine(&renderer("cloudflare"), &cloudflare(Some("abc123"), None), None).unwrap();
        assert!(problem.starts_with("PDF_RENDERER=cloudflare, mas CLOUDFLARE_API_TOKEN não está definido"));
        assert!(problem.contains("Browser Rendering - Edit"));

        let problem = pdf_engine(&renderer("cloudflare"), &cloudflare(None, None), None).unwrap();
        assert!(problem.contains("CLOUDFLARE_ACCOUNT_ID e CLOUDFLARE_API_TOKEN"));
    }

    #[test]
    fn chromium_is_still_required_when_it_prints() {
        let configured = cloudflare(Some("abc123"), Some("token"));

        assert!(
            pdf_engine(&renderer("chromium"), &configured, None)
                .is_some_and(|problem| problem.starts_with("nenhum Chromium ou Chrome foi encontrado"))
        );
        assert!(
            pdf_engine(
                &renderer("chromium"),
                &configured,
                Some(Path::new("/nonexistent/chromium"))
            )
            .is_some_and(|problem| problem.contains("/nonexistent/chromium"))
        );
    }

    #[test]
    fn an_unknown_renderer_is_a_problem() {
        let problem = pdf_engine(&renderer("gotenberg"), &cloudflare(None, None), None).unwrap();

        assert!(problem.starts_with("PDF_RENDERER (gotenberg) não é chromium nem cloudflare"));
    }

    #[test]
    fn local_disks_fail_and_buckets_pass() {
        let mut disks = BTreeMap::new();
        disks.insert(
            DOCUMENTS.to_owned(),
            DiskConfig::from(LocalDisk::new("storage/app/r2-docs")),
        );
        disks.insert(PHOTOS.to_owned(), DiskConfig::from(LocalDisk::new("storage/app/r2")));

        let problems = storage_disks(&disks);

        assert_eq!(problems.len(), 2);
        assert!(problems[0].contains("[r2-docs] é local"));
        assert!(problems[1].contains("[r2] é local"));

        disks.insert(
            DOCUMENTS.to_owned(),
            DiskConfig::from(S3Disk::new("visocare-docs", "auto")),
        );
        disks.insert(
            PHOTOS.to_owned(),
            DiskConfig::from(S3Disk::new("visocare-photos", "auto")),
        );

        assert!(storage_disks(&disks).is_empty());
    }
}
