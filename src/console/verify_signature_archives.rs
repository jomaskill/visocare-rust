use laravel::console::{Console, command};

use crate::support::signatures::integrity;

/// Recompute archived document hashes and report any mismatch.
///
/// Exits with status 1 when a document no longer matches, so the nightly run
/// is reported as failed rather than logged and forgotten.
#[command("signatures:verify")]
pub async fn verify_signature_archives(
    /// Check a single document by verification code.
    #[arg(long)]
    code: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let report = integrity::verify(code.as_deref()).await?;

    if report.failed.is_empty() {
        console.info(format!(
            "{} documento(s) conferido(s), nenhuma divergência.",
            report.checked
        ));

        return Ok(0);
    }

    console.error(format!(
        "{} de {} documento(s) NÃO conferem:",
        report.failed.len(),
        report.checked
    ));

    console.table(
        ["Código", "Documento", "Assinado em", "Caminho"],
        report.failed.iter().map(|event| {
            [
                event.formatted_verification_code(),
                event.document_label(),
                event.signed_at.strftime("%d/%m/%Y %H:%M").to_string(),
                event.storage_path.clone(),
            ]
        }),
    );

    Ok(1)
}
