use laravel::console::{Console, command};

use crate::actions::face_drawing_migration::{self, Outcome};

/// Wrap legacy facial drawing rasters as a single image object in procedures.markers.
///
/// Run `--dry-run` first to see the row count and check nothing is unreadable
/// that shouldn't be. The real run is safe to repeat: it only ever writes rows
/// whose `markers` is still empty.
#[command("procedures:migrate-face-drawing")]
pub async fn migrate_face_drawing_data(
    /// Report what would change without writing.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let report = face_drawing_migration::migrate(dry_run).await?;

    for row in &report.rows {
        match row.outcome {
            Outcome::Unreadable => console.warn(format!("Marcação ilegível: procedimento #{}", row.id)),
            Outcome::Migrated => console.line(format!("Procedimento #{} — {} bytes", row.id, row.bytes)),
        }
    }

    console.new_line();
    console.info(if dry_run {
        format!(
            "{} marcação(ões) seriam migrada(s), {} ilegível(is).",
            report.migrated, report.skipped
        )
    } else {
        format!(
            "{} marcação(ões) migrada(s), {} ilegível(is).",
            report.migrated, report.skipped
        )
    });

    Ok(())
}
