use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Dates;
use serde::Serialize;

use crate::models::{BugReport, User};
use crate::support::ulid::Ulid;
use crate::support::{legal_time, storage};

#[laravel::input]
#[validate(authenticated)]
pub struct NewBugReport {
    #[validate(
        required.message("Descreva o problema para enviar o relato."),
        max_length(5000).message("O relato deve ter no máximo 5000 caracteres."),
    )]
    pub description: String,
    #[validate(
        image.message("Envie um arquivo de imagem."),
        mimes("jpg", "jpeg", "png", "webp").message("A imagem deve ser JPG, PNG ou WEBP."),
        max_kilobytes(5120).message("A imagem deve ter no máximo 5 MB."),
    )]
    pub photo: Option<UploadedFile>,
    /// The page the report was opened from.
    pub page: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportRow {
    id: i64,
    description: String,
    created_at: Option<String>,
}

/// The reporter's ten latest reports, which the dialog lists under the form.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Vec<ReportRow>>> {
    let reports = BugReport::query()
        .filter(BugReport::user_id.eq(user.id))
        .order_by(BugReport::created_at.desc())
        .order_by(BugReport::id.desc())
        .limit(10)
        .get()
        .await?;

    let rows = reports
        .into_iter()
        .map(|report| {
            Ok(ReportRow {
                id: report.id,
                description: report.description.limit(80),
                created_at: report
                    .created_at
                    .map(|moment| moment.in_tz(legal_time::TIMEZONE))
                    .transpose()?
                    .map(|local| local.format("%d/%m/%Y %H:%M").to_string()),
            })
        })
        .collect::<laravel::Result<_>>()?;

    Ok(Json(rows))
}

/// The screenshot goes to the bucket first; if the row then fails to save the
/// file is removed again, so no orphan is left behind.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewBugReport>,
) -> laravel::Result<Redirect> {
    let archived = match &input.photo {
        Some(photo) => {
            let filename = format!("relato_{}.jpg", Ulid::generate());

            Some(storage::archive_bug_report_attachment(&photo.bytes().await?, &user, &filename).await?)
        }
        None => None,
    };

    let saved = create!(BugReport {
        user: &user,
        description: input.description,
        attachment_disk: archived.as_ref().map(|file| file.storage_disk.to_string()),
        attachment_path: archived.as_ref().map(|file| file.storage_path.clone()),
        attachment_byte_size: archived
            .as_ref()
            .map(|file| i64::try_from(file.byte_size).unwrap_or(i64::MAX)),
        page_path: page_path(input.page.as_deref()),
        route_name: None::<String>,
    })
    .await;

    if let Err(error) = saved {
        if let Some(file) = archived
            && let Err(cleanup) = storage::delete_document(file.storage_disk, &file.storage_path).await
        {
            tracing::error!(%cleanup, path = file.storage_path, "could not remove an orphaned bug report attachment");
        }

        return Err(error);
    }

    inertia::flash("toast", "Relato enviado. Obrigado!")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, bug_report: BugReport) -> laravel::Result<Redirect> {
    laravel::abort_unless(bug_report.user_id == user.id, 404)?;

    if let (Some(disk), Some(path)) = (
        bug_report.attachment_disk.as_deref().filter(|disk| !disk.is_empty()),
        bug_report.attachment_path.as_deref().filter(|path| !path.is_empty()),
    ) {
        storage::delete_document(disk, path).await?;
    }

    bug_report.delete().await?;

    inertia::flash("toast", "Relato excluído.")?;

    Ok(Redirect::back())
}

/// The path as the PHP app records it, `patients/42` without the leading
/// slash or a query string, and `/` for the home page.
fn page_path(page: Option<&str>) -> Option<String> {
    let path = page?.split(['?', '#']).next().unwrap_or_default();
    let path = path.trim_matches('/');

    Some(if path.is_empty() {
        "/".to_owned()
    } else {
        path.take(255).to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::page_path;

    #[test]
    fn the_page_is_recorded_as_the_php_app_records_it() {
        assert_eq!(page_path(Some("/patients/42?foo=bar")).as_deref(), Some("patients/42"));
        assert_eq!(page_path(Some("/")).as_deref(), Some("/"));
        assert_eq!(page_path(None), None);
    }
}
