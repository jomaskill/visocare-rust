use laravel::http::Download;
use laravel::prelude::*;
use laravel::storage;

use crate::models::BugReport;

/// Streams a report's screenshot to an admin. A missing object, or one whose
/// size no longer matches what was recorded on upload, answers as if there
/// were nothing there.
pub async fn show(bug_report: BugReport) -> laravel::Result<Response> {
    let (Some(disk), Some(path)) = (
        bug_report
            .attachment_disk
            .as_deref()
            .filter(|disk| !disk.trim().is_empty()),
        bug_report
            .attachment_path
            .as_deref()
            .filter(|path| !path.trim().is_empty()),
    ) else {
        return Err(laravel::abort(404));
    };

    let disk = storage::disk(disk)?;

    if !disk.exists(path).await? {
        tracing::error!(bug_report_id = bug_report.id, "Bug report attachment missing");

        return Err(laravel::abort(404));
    }

    let contents = disk.get(path).await?.to_vec();

    if bug_report.attachment_byte_size.unwrap_or_default() != i64::try_from(contents.len()).unwrap_or(i64::MAX) {
        tracing::error!(
            bug_report_id = bug_report.id,
            "Bug report attachment failed integrity check"
        );

        return Err(laravel::abort(404));
    }

    Ok(Download::new(format!("relato-{}.jpg", bug_report.id), contents)
        .content_type("image/jpeg")
        .with_headers([
            ("cache-control", "private, no-store, max-age=0"),
            ("x-content-type-options", "nosniff"),
            ("referrer-policy", "no-referrer"),
        ])
        .into_response())
}
