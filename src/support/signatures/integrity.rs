//! The sweep that re-reads every archived document and compares it to the hash
//! recorded at signing time. A signature nobody ever checks is a promise
//! nobody ever tested, so this runs nightly.

use laravel::stream::TryStreamExt;

use super::archiver;
use crate::models::SignatureEvent;

const PAGE_SIZE: u64 = 200;

/// How many archives were checked, and which ones no longer match their
/// recorded hash, in id order.
#[derive(Debug, Default)]
pub struct Report {
    pub checked: usize,
    pub failed: Vec<SignatureEvent>,
}

/// Checks every archived document, or only the one whose verification
/// `code` is given.
pub async fn verify(code: Option<&str>) -> laravel::Result<Report> {
    let mut query = SignatureEvent::query();

    if let Some(code) = code {
        query = query.filter(SignatureEvent::verification_code.eq(code));
    }

    let mut events = query.lazy_by_id(PAGE_SIZE);
    let mut report = Report::default();

    while let Some(event) = events.try_next().await? {
        report.checked += 1;

        if !archiver::verify(&event).await? {
            tracing::error!(
                signature_event_id = event.id,
                verification_code = event.verification_code,
                storage_path = event.storage_path,
                "Archived signed document no longer matches its recorded hash"
            );

            report.failed.push(event);
        }
    }

    Ok(report)
}
