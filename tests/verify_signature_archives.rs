use app::models::SignatureEvent;
use app::support::signatures::integrity;
use app::support::storage::DOCUMENTS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use sha2::{Digest, Sha256};

const SIGNED: &str = "conteúdo assinado";

async fn archived_event() -> laravel::Result<SignatureEvent> {
    let event = create!(SignatureEvent::factory() {
        document_sha256: hex::encode(Sha256::digest(SIGNED)),
    })
    .await?;

    storage::disk(&event.storage_disk)?
        .put(&event.storage_path, SIGNED.as_bytes().to_vec())
        .await?;

    Ok(event)
}

async fn tamper(event: &SignatureEvent) -> laravel::Result<()> {
    storage::disk(&event.storage_disk)?
        .put(&event.storage_path, b"adulterado".to_vec())
        .await
}

#[laravel::test]
async fn archives_that_still_match_report_no_failures(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    archived_event().await?;

    let report = integrity::verify(None).await?;

    assert_eq!(report.checked, 1);
    assert!(report.failed.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_tampered_archive_is_reported_as_failed(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let event = archived_event().await?;
    archived_event().await?;
    tamper(&event).await?;

    let report = integrity::verify(None).await?;

    assert_eq!(report.checked, 2);
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].id, event.id);

    Ok(())
}

#[laravel::test]
async fn a_missing_archive_is_reported_as_failed(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let event = archived_event().await?;
    storage::disk(DOCUMENTS)?.delete(&event.storage_path).await?;

    let report = integrity::verify(None).await?;

    assert_eq!(report.failed.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_code_narrows_the_check_to_a_single_document(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let matching = archived_event().await?;
    let other = archived_event().await?;
    tamper(&other).await?;

    let report = integrity::verify(Some(&matching.verification_code)).await?;

    assert_eq!(report.checked, 1);
    assert!(report.failed.is_empty());

    Ok(())
}

#[laravel::test]
async fn the_command_exits_successfully_when_every_archive_matches(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    archived_event().await?;
    archived_event().await?;

    app.command("signatures:verify")
        .await
        .assert_successful()
        .assert_error_output_contains("2 documento(s) conferido(s), nenhuma divergência.");

    Ok(())
}

#[laravel::test]
async fn the_command_fails_and_lists_an_archive_that_does_not_match(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let event = create!(SignatureEvent::factory() {
        document_sha256: hex::encode(Sha256::digest(SIGNED)),
        document_type: "contrato_pagamento_antecipado",
        signed_at: "2026-09-07T22:30:15Z".parse::<laravel::time::Timestamp>()?,
    })
    .await?;
    tamper(&event).await?;
    archived_event().await?;

    app.command("signatures:verify")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("1 de 2 documento(s) NÃO conferem:")
        .assert_output_contains(&event.formatted_verification_code())
        .assert_output_contains("Contrato com Pagamento Antecipado")
        .assert_output_contains("07/09/2026 22:30")
        .assert_output_contains(&event.storage_path);

    Ok(())
}

#[laravel::test]
async fn the_command_checks_one_document_by_its_code(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let matching = archived_event().await?;
    let other = archived_event().await?;
    tamper(&other).await?;

    app.command(&format!("signatures:verify --code={}", matching.verification_code))
        .await
        .assert_successful()
        .assert_error_output_contains("1 documento(s) conferido(s), nenhuma divergência.");

    Ok(())
}

#[laravel::test]
async fn archived_documents_are_reverified_every_night(app: Application) -> laravel::Result<()> {
    app.command("schedule:list")
        .await
        .assert_successful()
        .assert_output_contains("signatures:verify");

    Ok(())
}

#[laravel::test]
async fn failed_documents_are_labelled_as_the_agreement_screens_title_them(_app: Application) -> laravel::Result<()> {
    let image = SignatureEvent::factory().create().await?;
    let lips = create!(SignatureEvent::factory() {
        document_type: "procedure",
        document_subtype: "lips_filling",
    })
    .await?;
    let unknown_category = create!(SignatureEvent::factory() {
        document_type: "procedure",
        document_subtype: "desconhecido",
    })
    .await?;
    let unknown_type = create!(SignatureEvent::factory() { document_type: "outro_documento" }).await?;

    assert_eq!(image.document_label(), "Autorização de Uso de Imagem");
    assert_eq!(lips.document_label(), "Termo de Consentimento — Preenchimento Labial");
    assert_eq!(unknown_category.document_label(), "Termo de Consentimento");
    assert_eq!(unknown_type.document_label(), "outro_documento");

    Ok(())
}
