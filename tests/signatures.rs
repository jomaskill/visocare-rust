use app::models::{Patient, PendingSignature, SignatureEvent, SignatureEvidenceIsImmutable, SignatureProvenance, User};
use app::support::signatures::{TEMPLATE_VERSION, archiver, content_hash, verification_code};
use app::support::storage::DOCUMENTS;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

#[laravel::test]
async fn a_signature_event_cannot_be_updated(_app: Application) -> laravel::Result<()> {
    let mut event = SignatureEvent::factory().create().await?;
    let name = event.signer_name.clone();

    let error = update!(event {
        signer_name: "Outro Nome"
    })
    .await
    .expect_err("evidence is append-only");

    assert!(error.is::<SignatureEvidenceIsImmutable>());
    assert_eq!(SignatureEvent::find_or_fail(event.id).await?.signer_name, name);

    Ok(())
}

#[laravel::test]
async fn a_signature_event_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let event = SignatureEvent::factory().create().await?;

    let error = event.clone().delete().await.expect_err("evidence is append-only");

    assert!(error.is::<SignatureEvidenceIsImmutable>());
    app.assert_model_exists(&event).await;

    Ok(())
}

#[laravel::test]
async fn factory_states_describe_the_evidence(_app: Application) -> laravel::Result<()> {
    let live = SignatureEvent::factory().create().await?;
    let remote = SignatureEvent::factory().through_public_link().create().await?;
    let backfilled = SignatureEvent::factory().backfilled().create().await?;
    let professional = SignatureEvent::factory().professional().create().await?;

    assert!(live.is_advanced());
    assert!(remote.is_advanced());
    assert_eq!(backfilled.provenance, SignatureProvenance::Backfilled);
    assert!(!backfilled.is_advanced());
    assert_eq!(
        professional.formatted_signer_registry().as_deref(),
        Some("CRO MG-069427")
    );
    assert_eq!(live.masked_cpf().as_deref(), Some("529.***.***-25"));
    assert_eq!(live.document_version, TEMPLATE_VERSION);
    assert_eq!(live.verification_code.len(), 12);
    assert_ne!(live.verification_code, remote.verification_code);

    Ok(())
}

#[laravel::test]
async fn a_generated_code_is_not_already_in_use(_app: Application) -> laravel::Result<()> {
    let event = SignatureEvent::factory().create().await?;

    let code = verification_code::generate().await?;

    assert_eq!(code.len(), 12);
    assert_ne!(code, event.verification_code);

    Ok(())
}

#[laravel::test]
async fn a_pending_signature_holds_the_figures_it_was_given_for(_app: Application) -> laravel::Result<()> {
    let form = json!({ "valor_total": "1.200,00", "parcelas": [{ "valor": "1.200,00" }] });
    let mut pending = PendingSignature::factory()
        .for_document(r"App\Models\PatientAgreement", 42, &form)
        .create()
        .await?;

    assert!(pending.matches_form_data(&json!({ "parcelas": [{ "valor": "1.200,00" }], "valor_total": "1.200,00" })));
    assert!(!pending.matches_form_data(&json!({ "valor_total": "1.300,00", "parcelas": [{ "valor": "1.300,00" }] })));

    let waiting = PendingSignature::query()
        .filter(PendingSignature::pending_for(r"App\Models\PatientAgreement", 42))
        .count()
        .await?;
    assert_eq!(waiting, 1);

    // Not evidence yet, so it stays editable.
    update!(pending {
        consumed_at: laravel::now()
    })
    .await?;

    let waiting = PendingSignature::query()
        .filter(PendingSignature::pending_for(r"App\Models\PatientAgreement", 42))
        .count()
        .await?;
    assert_eq!(waiting, 0);

    Ok(())
}

#[laravel::test]
async fn an_empty_draft_hashes_like_the_php_app(_app: Application) -> laravel::Result<()> {
    let pending = PendingSignature::factory().create().await?;

    assert_eq!(
        pending.content_sha256,
        "4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
    );
    assert_eq!(pending.content_sha256, content_hash::of(&json!([])));

    Ok(())
}

#[laravel::test]
async fn a_signed_pdf_is_archived_with_the_hash_of_its_bytes(_app: Application) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let user = create!(User::factory() { slug: "dra-ana" }).await?;
    let patient = create!(Patient::factory() { user: &user, slug: "jose-silva" }).await?;
    let seal = archiver::Seal::new().await?;
    let code = seal.verification_code.clone();
    let pdf = b"%PDF-1.4 documento assinado";

    let archive = archiver::archive(
        seal,
        pdf,
        &user,
        &patient,
        "autorizacao_imagem",
        at("2026-09-07T22:30:15Z"),
    )
    .await?;

    assert_eq!(archive.sha256, hex::encode(Sha256::digest(pdf)));
    assert_eq!(archive.byte_size, pdf.len());
    assert_eq!(archive.disk, DOCUMENTS);
    assert_eq!(archive.verification_code, code);
    assert_eq!(
        archive.path,
        format!(
            "user_dra-ana/patients/jose-silva/agreements/autorizacao_imagem_20260907_223015_{}.pdf",
            code[..6].to_lowercase()
        )
    );

    documents.assert_contents(&archive.path, pdf.as_slice()).await;
    assert!(archiver::matches(archive.disk, &archive.path, &archive.sha256).await?);

    Ok(())
}

#[laravel::test]
async fn integrity_fails_once_the_archive_is_altered_or_gone(_app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let pdf = b"%PDF-1.4 original";
    let event = create!(SignatureEvent::factory() {
        storage_path: "user_test/agreements/a.pdf",
        document_sha256: hex::encode(Sha256::digest(pdf)),
    })
    .await?;
    let disk = storage::disk(DOCUMENTS)?;

    disk.put("user_test/agreements/a.pdf", pdf.to_vec()).await?;
    assert!(archiver::verify(&event).await?);

    disk.put("user_test/agreements/a.pdf", b"%PDF adulterado".to_vec())
        .await?;
    assert!(!archiver::verify(&event).await?);

    disk.delete("user_test/agreements/a.pdf").await?;
    assert!(!archiver::verify(&event).await?);

    Ok(())
}

#[laravel::test]
async fn the_audit_trail_prints_the_code_its_qr_and_the_template(_app: Application) -> laravel::Result<()> {
    let seal = archiver::Seal::new().await?;

    let verification = seal.verification();

    assert_eq!(verification.code, seal.verification_code);
    assert_eq!(verification.formatted_code.len(), 14);
    assert!(
        verification
            .url
            .ends_with(&format!("/verificar/{}", seal.verification_code))
    );
    assert_eq!(verification.template_version, TEMPLATE_VERSION);
    assert!(
        verification
            .qr
            .expect("a qr code")
            .starts_with("data:image/png;base64,")
    );

    Ok(())
}
