use laravel::console::{Console, command};

use crate::actions::erasure;
use crate::models::Patient;
use crate::support::retention;

/// Erase archived patient records whose legal retention period has ended.
///
/// Deliberately a command rather than a scheduled sweep: erasing a
/// prontuário is irreversible, and the clinic decides when it happens.
#[command("patients:purge-expired")]
pub async fn purge_expired_patient_records(
    /// Report what would be erased without erasing it.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let archived = Patient::query()
        .filter(Patient::deleted_at.is_not_null())
        .order_by(Patient::id)
        .get()
        .await?;

    let mut erased = 0;

    for patient in archived {
        let ends_at = retention::ends_for(&patient).await?;

        if ends_at.is_some_and(|ends_at| ends_at > laravel::now().timestamp()) {
            continue;
        }

        let id = patient.id;

        if erasure::has_google_calendar_events(&patient).await? {
            console.line(format!(
                "Paciente #{id} — mantido: tem eventos no Google Agenda, que este app ainda não apaga"
            ));

            continue;
        }

        let until = ends_at.map_or_else(
            || "sem documentos assinados".to_owned(),
            |ends_at| ends_at.strftime("%d/%m/%Y").to_string(),
        );

        console.line(format!("Paciente #{id} — guarda até {until}"));

        if !dry_run {
            erasure::purge(patient, None).await?;
        }

        erased += 1;
    }

    console.new_line();
    console.info(if dry_run {
        format!("{erased} registro(s) seriam eliminados.")
    } else {
        format!("{erased} registro(s) eliminados.")
    });

    Ok(())
}
