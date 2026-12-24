use laravel::http::Download;
use laravel::prelude::*;
use laravel::storage;
use sha2::{Digest, Sha256};

use crate::models::{SignatureEvent, SignatureProvenance, SignerRole, SigningChannel};
use crate::support::signatures::archiver;
use crate::support::ulid::Ulid;

/// Archived documents larger than this are refused when read back.
const MAX_DOCUMENT_BYTES: u64 = 64 * 1024 * 1024;

/// Hands the signer the exact PDF that was archived when they signed through
/// a public link. The signed URL is the only credential, so anything short of
/// a live public-link signature by the signing party, or bytes that no longer
/// match the recorded hash, answers as if there were nothing there.
pub async fn show(Params(ulid): Params<String>) -> laravel::Result<Response> {
    let Ok(ulid) = ulid.parse::<Ulid>() else {
        return Err(laravel::abort(404));
    };

    let event = SignatureEvent::query()
        .filter(SignatureEvent::ulid.eq(ulid))
        .first()
        .await?;

    let Some(event) = event.filter(can_be_downloaded) else {
        return Err(laravel::abort(404));
    };

    let Some(contents) = archived_contents(&event).await? else {
        tracing::error!(signature_event_id = event.id, "Public signed document archive missing");

        return Err(laravel::abort(404));
    };

    let matches_hash = archiver::constant_time_eq(
        event.document_sha256.as_bytes(),
        hex::encode(Sha256::digest(&contents)).as_bytes(),
    );
    let matches_size = usize::try_from(event.document_byte_size).is_ok_and(|size| size == contents.len());

    if !matches_hash || !matches_size {
        tracing::error!(
            signature_event_id = event.id,
            "Public signed document archive failed integrity check"
        );

        return Err(laravel::abort(404));
    }

    Ok(Download::new("documento-assinado.pdf", contents)
        .with_headers([
            ("cache-control", "private, no-store, max-age=0"),
            ("x-content-type-options", "nosniff"),
            ("referrer-policy", "no-referrer"),
        ])
        .into_response())
}

/// Only the signing party's own copy: the patient, or the guardian who
/// signed for them, never the professional's counter-signature.
fn can_be_downloaded(event: &SignatureEvent) -> bool {
    event.signing_channel == SigningChannel::PublicLink
        && matches!(event.signer_role, SignerRole::Patient | SignerRole::LegalGuardian)
        && event.provenance == SignatureProvenance::Live
        && is_filled(event.link_fingerprint.as_deref())
        && is_filled(Some(&event.storage_disk))
        && is_filled(Some(&event.storage_path))
        && is_filled(Some(&event.document_sha256))
        && event.document_byte_size > 0
}

fn is_filled(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.trim().is_empty())
}

async fn archived_contents(event: &SignatureEvent) -> laravel::Result<Option<Vec<u8>>> {
    let disk = storage::disk(&event.storage_disk)?;

    if !disk.exists(&event.storage_path).await? {
        return Ok(None);
    }

    Ok(Some(
        disk.get_with_limit(&event.storage_path, MAX_DOCUMENT_BYTES)
            .await?
            .to_vec(),
    ))
}
