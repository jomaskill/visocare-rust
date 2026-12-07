use laravel::config::Config;
use laravel::config::filesystems::DiskConfig;
use laravel::console::{Console, command};

use crate::config::proxies::TrustedProxies;
use crate::support::signing_links::SigningLinkSettings;
use crate::support::storage::DOCUMENTS;

/// Report configuration that would weaken signature evidence.
///
/// None of these fail at runtime: a misconfigured deployment keeps signing
/// documents happily, and the damage only shows up when one is challenged.
/// Read-only: it reads config and nothing else.
#[command("signatures:doctor")]
pub async fn check_signature_configuration(console: &mut Console) -> u8 {
    let problems = problems(&laravel::config());

    if problems.is_empty() {
        console.info("Configuração de assinaturas sem pendências.");

        return 0;
    }

    for problem in problems {
        console.warn(format!("• {problem}"));
    }

    1
}

fn problems(config: &Config) -> Vec<String> {
    let mut problems = Vec::new();

    if config.app.env.is_production() {
        problems.extend(archive_disk(config.filesystems.disks.get(DOCUMENTS)));
        problems.extend(trusted_proxies(&config.section::<TrustedProxies>().setting));
    }

    if !config.section::<SigningLinkSettings>().require_challenge_data {
        problems.push(
            "SIGNATURES_REQUIRE_CHALLENGE_DATA está desligado: links podem ser enviados a pacientes \
             sem CPF e data de nascimento no cadastro, e essas assinaturas provam apenas a posse do link."
                .to_owned(),
        );
    }

    problems
}

/// Signed documents always go to the `r2-docs` disk here (the PHP app's
/// `SIGNATURE_ARCHIVE_DISK` has no counterpart), so the disk is judged by
/// what it is configured as rather than by its name.
fn archive_disk(disk: Option<&DiskConfig>) -> Vec<String> {
    let mut problems = Vec::new();

    if matches!(disk, Some(DiskConfig::Local(_))) {
        problems.push(format!(
            "O disco de arquivamento [{DOCUMENTS}] é local: os PDFs assinados ficam no servidor local, \
             sem a durabilidade que a prova de integridade pressupõe. Configure R2_DOCS_BUCKET."
        ));
    }

    let public = match disk {
        Some(DiskConfig::Local(disk)) => disk.public,
        Some(DiskConfig::S3(disk)) => disk.public_url.is_some(),
        Some(DiskConfig::LaravelCloud(disk)) => disk.public_url.is_some(),
        _ => false,
    };

    if public {
        problems.push(format!(
            "O disco [{DOCUMENTS}] é público: documentos com CPF e dados de saúde ficariam \
             acessíveis por URL (LGPD art. 11)."
        ));
    }

    problems
}

fn trusted_proxies(setting: &str) -> Option<String> {
    (setting.trim() == "*").then(|| {
        "TRUSTED_PROXIES=* confia em qualquer X-Forwarded-For: o endereço IP registrado \
         em cada assinatura passa a ser escolhido por quem assina."
            .to_owned()
    })
}

#[cfg(test)]
mod tests {
    use laravel::config::filesystems::{LocalDisk, S3Disk};

    use super::*;

    #[test]
    fn a_private_bucket_passes() {
        let disk = DiskConfig::from(S3Disk::new("visocare-docs", "auto"));

        assert!(archive_disk(Some(&disk)).is_empty());
    }

    #[test]
    fn a_local_disk_fails_and_names_the_bucket_to_configure() {
        let disk = DiskConfig::from(LocalDisk::new("storage/app/r2-docs"));
        let problems = archive_disk(Some(&disk));

        assert_eq!(problems.len(), 1);
        assert!(problems[0].starts_with("O disco de arquivamento [r2-docs] é local"));
        assert!(problems[0].ends_with("Configure R2_DOCS_BUCKET."));
    }

    #[test]
    fn a_public_disk_fails_and_cites_the_lgpd() {
        let bucket = DiskConfig::from(S3Disk::new("visocare-docs", "auto").public_url("https://docs.example.com"));
        let problems = archive_disk(Some(&bucket));

        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("[r2-docs] é público"));
        assert!(problems[0].contains("LGPD art. 11"));

        let local = DiskConfig::from(LocalDisk::new("storage/app/r2-docs").public());

        assert_eq!(archive_disk(Some(&local)).len(), 2);
    }

    #[test]
    fn only_a_wildcard_proxy_setting_fails() {
        assert_eq!(trusted_proxies("cloudflare"), None);
        assert_eq!(trusted_proxies(""), None);
        assert!(trusted_proxies(" * ").is_some_and(|problem| problem.starts_with("TRUSTED_PROXIES=*")));
    }
}
