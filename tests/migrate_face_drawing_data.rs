use app::actions::face_drawing_migration::{MigratedRow, Outcome, migrate};
use app::models::{Patient, Procedure, SignatureEvent, User};
use app::support::face_markers::legacy_image;
use app::support::signatures::integrity;
use app::support::storage::DOCUMENTS;
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// A real 1x1 PNG.
const RASTER: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

async fn procedure(patient: &Patient, raster: &str, markers: Option<Value>) -> laravel::Result<Procedure> {
    let procedure = create!(Procedure::factory() { patient: patient, face_drawing_data: raster }).await?;

    // `create!` would store a JSON `null`; the PHP app leaves SQL NULL behind.
    db::table("procedures")
        .filter(col("id").eq(procedure.id))
        .update(values! { markers: markers })
        .await?;

    Procedure::find_or_fail(procedure.id).await
}

fn migrated(procedure: &Procedure, raster: &str) -> MigratedRow {
    MigratedRow {
        outcome: Outcome::Migrated,
        id: procedure.id,
        bytes: raster.len(),
    }
}

fn unreadable(procedure: &Procedure, raster: &str) -> MigratedRow {
    MigratedRow {
        outcome: Outcome::Unreadable,
        id: procedure.id,
        bytes: raster.len(),
    }
}

async fn markers_of(procedure: &Procedure) -> laravel::Result<Option<Value>> {
    Ok(Procedure::find_or_fail(procedure.id).await?.markers)
}

#[laravel::test]
async fn migrates_a_readable_raster_skips_an_unreadable_one_and_leaves_a_started_list_alone(
    _app: Application,
) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;
    let a = procedure(&patient, RASTER, None).await?;
    let b = procedure(&patient, "garbage", None).await?;
    let c = procedure(&patient, RASTER, Some(json!([]))).await?;

    let report = migrate(false).await?;

    assert_eq!(report.rows, vec![migrated(&a, RASTER), unreadable(&b, "garbage")]);
    assert_eq!((report.migrated, report.skipped), (1, 1));

    let fresh = Procedure::find_or_fail(a.id).await?;
    assert_eq!(fresh.markers, Some(json!([legacy_image(RASTER)])));
    assert_eq!(fresh.face_drawing_data.as_deref(), Some(RASTER));
    assert_eq!(fresh.updated_at, a.updated_at);
    assert_eq!(markers_of(&b).await?, None);
    assert_eq!(markers_of(&c).await?, Some(json!([])));

    Ok(())
}

#[laravel::test]
async fn the_editor_shows_the_migrated_raster_as_its_legacy_image(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = procedure(&patient, RASTER, None).await?;

    migrate(false).await?;

    app.get(format!("/patients/{}/procedures/{}/edit", patient.id, procedure.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("markers", json!([legacy_image(RASTER)]));

    Ok(())
}

#[laravel::test]
async fn a_second_run_migrates_nothing_new(_app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;
    procedure(&patient, RASTER, None).await?;

    migrate(false).await?;
    let report = migrate(false).await?;

    assert_eq!(report.migrated, 0);
    assert!(report.rows.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_dry_run_reports_what_a_real_run_would_and_writes_nothing(_app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;
    let a = procedure(&patient, RASTER, None).await?;
    let b = procedure(&patient, "garbage", None).await?;

    let dry = migrate(true).await?;

    assert_eq!(markers_of(&a).await?, None);
    assert_eq!(markers_of(&b).await?, None);
    assert_eq!(
        Procedure::find_or_fail(a.id).await?.face_drawing_data.as_deref(),
        Some(RASTER)
    );

    let real = migrate(false).await?;

    assert_eq!(dry.rows, real.rows);
    assert_eq!((dry.migrated, dry.skipped), (real.migrated, real.skipped));

    Ok(())
}

#[laravel::test]
async fn no_candidates_and_empty_rasters_report_nothing(_app: Application) -> laravel::Result<()> {
    assert!(migrate(false).await?.rows.is_empty());

    let patient = Patient::factory().create().await?;
    procedure(&patient, "", None).await?;

    let report = migrate(false).await?;

    assert!(report.rows.is_empty());
    assert_eq!((report.migrated, report.skipped), (0, 0));

    Ok(())
}

#[laravel::test]
async fn rows_come_in_ascending_id_order_across_pages(_app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;
    let mut ids = Vec::new();

    for i in 0..53 {
        let raster = if i % 2 == 0 { RASTER } else { "garbage" };
        ids.push(procedure(&patient, raster, None).await?.id);
    }

    let report = migrate(false).await?;

    assert_eq!(report.rows.iter().map(|row| row.id).collect::<Vec<_>>(), ids);
    assert_eq!((report.migrated, report.skipped), (27, 26));

    Ok(())
}

#[laravel::test]
async fn an_interrupted_run_picks_up_only_the_rows_left_behind(_app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;
    let first = procedure(&patient, RASTER, None).await?;
    let second = procedure(&patient, RASTER, None).await?;

    migrate(false).await?;
    db::table("procedures")
        .filter(col("id").eq(first.id))
        .update(values! { markers: None::<Value> })
        .await?;

    let report = migrate(false).await?;

    assert_eq!(report.rows, vec![migrated(&first, RASTER)]);
    assert_eq!(markers_of(&first).await?, Some(json!([legacy_image(RASTER)])));
    assert_eq!(markers_of(&second).await?, Some(json!([legacy_image(RASTER)])));

    Ok(())
}

#[laravel::test]
async fn the_command_reports_each_row_and_the_totals(app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;
    let readable = procedure(&patient, RASTER, None).await?;
    let garbage = procedure(&patient, "garbage", None).await?;

    app.command("procedures:migrate-face-drawing")
        .await
        .assert_successful()
        .assert_output_contains(&format!("Procedimento #{} — {} bytes", readable.id, RASTER.len()))
        .assert_error_output_contains(&format!("Marcação ilegível: procedimento #{}", garbage.id))
        .assert_error_output_contains("1 marcação(ões) migrada(s), 1 ilegível(is).");

    Ok(())
}

#[laravel::test]
async fn the_command_dry_run_writes_nothing(app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;
    let procedure = procedure(&patient, RASTER, None).await?;

    app.command("procedures:migrate-face-drawing --dry-run")
        .await
        .assert_successful()
        .assert_error_output_contains("1 marcação(ões) seriam migrada(s), 0 ilegível(is).");

    assert_eq!(markers_of(&procedure).await?, None);

    Ok(())
}

#[laravel::test]
async fn the_command_with_no_candidates_reports_zero(app: Application) -> laravel::Result<()> {
    app.command("procedures:migrate-face-drawing")
        .await
        .assert_successful()
        .assert_error_output_contains("0 marcação(ões) migrada(s), 0 ilegível(is).");

    Ok(())
}

#[laravel::test]
async fn the_command_never_touches_archived_signed_documents(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let signed = "conteúdo assinado";
    let event = create!(SignatureEvent::factory() { document_sha256: hex::encode(Sha256::digest(signed)) }).await?;
    storage::disk(&event.storage_disk)?
        .put(&event.storage_path, signed.as_bytes().to_vec())
        .await?;

    let patient = Patient::factory().create().await?;
    procedure(&patient, RASTER, None).await?;

    app.command("procedures:migrate-face-drawing").await.assert_successful();

    let report = integrity::verify(None).await?;
    assert_eq!(report.checked, 1);
    assert!(report.failed.is_empty());

    Ok(())
}
