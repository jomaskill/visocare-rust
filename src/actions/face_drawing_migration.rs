use laravel::db::{self, values};
use laravel::stream::TryStreamExt;
use serde_json::Value;

use crate::models::Procedure;
use crate::support::face_markers::{self, legacy_image};

const PAGE_SIZE: u64 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Wrapped into `markers`, or would be on a real run.
    Migrated,
    /// Not an inline base64 raster: reported, never written.
    Unreadable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MigratedRow {
    pub outcome: Outcome,
    pub id: i64,
    pub bytes: usize,
}

/// One run's rows, in ascending procedure id order.
#[derive(Debug, Default)]
pub struct Report {
    pub rows: Vec<MigratedRow>,
    pub migrated: usize,
    pub skipped: usize,
}

/// Wraps every readable legacy `procedures.face_drawing_data` raster as the
/// single legacy `image` object in `markers`, across every professional's
/// procedures.
///
/// `face_drawing_data` is never written, so a bad run can always be redone
/// from the source. Each row is its own `UPDATE .. WHERE id = ? AND markers
/// IS NULL` on the raw table, which leaves `updated_at` alone and lets a
/// professional saving the same procedure in the editor meanwhile win the
/// row; an interrupted run can simply be run again.
pub async fn migrate(dry_run: bool) -> laravel::Result<Report> {
    let mut report = Report::default();

    let mut pages = db::table("procedures")
        .select((Procedure::id, Procedure::face_drawing_data))
        .filter(Procedure::markers.is_null())
        .filter(Procedure::face_drawing_data.is_not_null())
        .filter(Procedure::face_drawing_data.ne(""))
        .chunk_by_id::<(i64, String)>(PAGE_SIZE, "id");

    while let Some(page) = pages.try_next().await? {
        for (id, raster) in page {
            let image = legacy_image(&raster);
            let bytes = raster.len();

            // The editor's own normaliser decides what counts as a readable raster,
            // so a migrated row is always one the pad will mount.
            if face_markers::normalize(std::slice::from_ref(&image)).is_empty() {
                report.rows.push(MigratedRow {
                    outcome: Outcome::Unreadable,
                    id,
                    bytes,
                });
                report.skipped += 1;

                continue;
            }

            report.rows.push(MigratedRow {
                outcome: Outcome::Migrated,
                id,
                bytes,
            });
            report.migrated += 1;

            if !dry_run {
                db::table("procedures")
                    .filter(Procedure::id.eq(id))
                    .filter(Procedure::markers.is_null())
                    .update(values! { markers: Value::Array(vec![image]) })
                    .await?;
            }
        }
    }

    Ok(report)
}
