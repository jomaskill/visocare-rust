//! The single place a signed PDF is hashed, archived and later re-checked.
//!
//! Two constraints set the order of operations:
//!
//! 1. A PDF render is not reproducible (it stamps its own creation date), so
//!    the caller renders exactly once and hands the bytes here. Integrity can
//!    only ever be proved against archived bytes, never against a re-render.
//! 2. The document prints its own verification code, which belongs to a row
//!    that does not exist until the bytes are hashed. [`Seal::new`] draws the
//!    identifiers before the render, so the printed code and the persisted
//!    row agree by construction.
//!
//! The upload happens before the caller's database transaction, on purpose. A
//! failed write after a good upload leaves an orphan object, which is harmless
//! and prunable; the reverse would leave a "signed" row pointing at bytes that
//! do not exist, which is a hole in the evidence.

use laravel::storage;
use laravel::time::Timestamp;
use laravel::url;
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::{TEMPLATE_VERSION, qr_code, verification_code};
use crate::models::{Patient, SignatureEvent, User};
use crate::support::storage as documents;
use crate::support::ulid::Ulid;

/// Archived documents larger than this are refused when read back.
const MAX_DOCUMENT_BYTES: u64 = 64 * 1024 * 1024;

/// The identifiers a document is printed with, drawn before it is rendered.
#[derive(Clone, Debug)]
pub struct Seal {
    pub ulid: Ulid,
    pub verification_code: String,
}

/// What the audit-trail page prints. There is no document hash: a page cannot
/// contain the hash of the file that contains it, so the hash is published on
/// the verification page and a reader recomputes it over the whole PDF.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verification {
    pub ulid: String,
    pub code: String,
    pub formatted_code: String,
    pub url: String,
    pub template_version: &'static str,
    pub qr: Option<String>,
}

/// A signed PDF in the private bucket, with the hash of exactly those bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct SignedArchive {
    pub ulid: Ulid,
    pub verification_code: String,
    pub sha256: String,
    pub byte_size: usize,
    pub disk: &'static str,
    pub path: String,
}

/// The stored object's size did not match the bytes that were hashed, so
/// nothing may be persisted for it.
#[derive(Debug, thiserror::Error)]
#[error("Archived document [{path}] is {} bytes, expected {expected}.", actual.map_or_else(|| "missing".to_owned(), |size| size.to_string()))]
pub struct DocumentArchiveFailed {
    pub path: String,
    pub expected: usize,
    pub actual: Option<u64>,
}

impl Seal {
    pub async fn new() -> laravel::Result<Self> {
        Ok(Self {
            ulid: Ulid::generate(),
            verification_code: verification_code::generate().await?,
        })
    }

    pub fn verification(&self) -> Verification {
        let url = verification_url(&self.verification_code);

        Verification {
            ulid: self.ulid.to_string(),
            code: self.verification_code.clone(),
            formatted_code: verification_code::format(&self.verification_code),
            qr: qr_code::data_uri(&url),
            url,
            template_version: TEMPLATE_VERSION,
        }
    }
}

/// The public page a printed code points at.
pub fn verification_url(code: &str) -> String {
    url::to(&format!("/verificar/{code}"))
}

/// Hashes the rendered `pdf`, uploads it under the patient's `agreements`
/// folder and confirms the stored object holds every byte.
pub async fn archive(
    seal: Seal,
    pdf: &[u8],
    owner: &User,
    patient: &Patient,
    filename_prefix: &str,
    now: Timestamp,
) -> laravel::Result<SignedArchive> {
    let sha256 = hex::encode(Sha256::digest(pdf));
    let filename = format!(
        "{filename_prefix}_{}_{}.pdf",
        now.strftime("%Y%m%d_%H%M%S"),
        seal.verification_code[..6].to_lowercase(),
    );

    let uploaded = documents::archive_document(pdf, owner, patient, "agreements", &filename).await?;
    let stored = stored_size(uploaded.storage_disk, &uploaded.storage_path).await?;

    if stored != Some(uploaded.byte_size as u64) {
        return Err(DocumentArchiveFailed {
            path: uploaded.storage_path,
            expected: uploaded.byte_size,
            actual: stored,
        }
        .into());
    }

    Ok(SignedArchive {
        ulid: seal.ulid,
        verification_code: seal.verification_code,
        sha256,
        byte_size: uploaded.byte_size,
        disk: uploaded.storage_disk,
        path: uploaded.storage_path,
    })
}

/// Recomputes the archived document's hash and compares it to the one
/// recorded at signing. This reads the real bytes rather than trusting any
/// stored size, because a later modification being detectable is the claim
/// the whole scheme rests on.
pub async fn verify(event: &SignatureEvent) -> laravel::Result<bool> {
    matches(&event.storage_disk, &event.storage_path, &event.document_sha256).await
}

/// Whether the object at `path` still hashes to `expected_sha256`. A missing
/// object never matches.
pub async fn matches(disk: &str, path: &str, expected_sha256: &str) -> laravel::Result<bool> {
    let disk = storage::disk(disk)?;

    if !disk.exists(path).await? {
        return Ok(false);
    }

    let contents = disk.get_with_limit(path, MAX_DOCUMENT_BYTES).await?;

    Ok(constant_time_eq(
        expected_sha256.as_bytes(),
        hex::encode(Sha256::digest(&contents)).as_bytes(),
    ))
}

async fn stored_size(disk: &str, path: &str) -> laravel::Result<Option<u64>> {
    let disk = storage::disk(disk)?;

    if !disk.exists(path).await? {
        return Ok(None);
    }

    Ok(Some(disk.size(path).await?))
}

/// `hash_equals`: the comparison takes as long whatever the first difference.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |difference, (x, y)| difference | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_hashes_compare_equal() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
    }

    #[test]
    fn a_failed_archive_names_the_missing_bytes() {
        let missing = DocumentArchiveFailed {
            path: "a.pdf".into(),
            expected: 10,
            actual: None,
        };
        let short = DocumentArchiveFailed {
            path: "a.pdf".into(),
            expected: 10,
            actual: Some(4),
        };

        assert_eq!(
            missing.to_string(),
            "Archived document [a.pdf] is missing bytes, expected 10."
        );
        assert_eq!(short.to_string(), "Archived document [a.pdf] is 4 bytes, expected 10.");
    }
}
