use app::models::{
    Patient, PatientAgreement, PatientAgreementType, PhotoLabel, Procedure, ProcedurePhoto, SignatureEvent, SignerRole,
    User,
};
use app::support::storage::{DOCUMENTS, PHOTOS};
use laravel::http::client;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil;
use sha2::{Digest, Sha256};

const CONSENT: &str = "%PDF-1.4 autorizacao assinada";

/// The prontuário prints through Browser Rendering, which can be faked.
fn on_cloudflare() -> Application {
    app::testing::configure()
        .with_envs([
            ("PDF_RENDERER", "cloudflare"),
            ("CLOUDFLARE_ACCOUNT_ID", "acc-123"),
            ("CLOUDFLARE_API_TOKEN", "test-token"),
        ])
        .create()
}

fn dossier_of(patient: &Patient) -> String {
    format!("/patients/{}/dossier", patient.id)
}

fn printed() -> client::FakeResponse {
    client::response()
        .header("content-type", "application/pdf")
        .body("%PDF-1.7 prontuario")
}

#[laravel::test(app = on_cloudflare)]
async fn the_dossier_gathers_every_record_in_one_file(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with("api.cloudflare.com/*", printed())
        .prevent_stray_requests();
    let documents = storage::fake(DOCUMENTS)?;
    let photos = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Conceição" }).await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        procedure_date: civil::date(2026, 9, 10),
    })
    .await?;
    let photo = create!(ProcedurePhoto::factory() {
        procedure: &procedure,
        storage_path: "fotos/ana.jpg",
        label: PhotoLabel::Before,
    })
    .await?;
    let hash = hex::encode(Sha256::digest(CONSENT));

    for (role, name) in [
        (SignerRole::Patient, "Ana Conceição"),
        (SignerRole::Professional, "Emily Souza"),
    ] {
        create!(SignatureEvent::factory() {
            patient: &patient,
            signer_role: role,
            signer_name: name,
            document_sha256: &hash,
            storage_disk: DOCUMENTS,
            storage_path: "documentos/ana.pdf",
        })
        .await?;
    }

    documents.put("documentos/ana.pdf", CONSENT).await?;
    photos.put("fotos/ana.jpg", "foto da Ana").await?;

    let response = app.get(dossier_of(&patient)).acting_as(&user).await;

    response
        .assert_ok()
        .assert_header("content-type", "application/zip")
        .assert_header_contains("content-disposition", "dossie_ana-conceicao_")
        .assert_header_contains("cache-control", "no-store");

    let zip = String::from_utf8_lossy(response.bytes()).into_owned();

    assert!(zip.starts_with("PK\u{3}\u{4}"));
    assert!(zip.contains("%PDF-1.7 prontuario"));
    assert!(zip.contains("foto da Ana"));
    assert!(zip.contains(&format!("procedimento-{}_antes_{}.jpg", procedure.id, photo.id)));
    // Two signers, one document.
    assert_eq!(zip.matches(CONSENT).count(), 1);
    assert!(zip.contains("Emily Souza"));
    assert!(zip.contains("Paciente"));
    assert!(zip.contains("Igual ao arquivo registrado na assinatura."));

    Ok(())
}

#[laravel::test(app = on_cloudflare)]
async fn the_index_admits_what_is_missing_or_altered(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with("api.cloudflare.com/*", printed())
        .prevent_stray_requests();
    let documents = storage::fake(DOCUMENTS)?;
    let _photos = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    create!(SignatureEvent::factory() {
        patient: &patient,
        storage_disk: DOCUMENTS,
        storage_path: "alterado.pdf",
    })
    .await?;
    create!(SignatureEvent::factory() {
        patient: &patient,
        storage_disk: DOCUMENTS,
        storage_path: "sumiu.pdf",
    })
    .await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
        signed_at: laravel::now(),
    })
    .await?;
    documents.put("alterado.pdf", "outro conteúdo").await?;

    let response = app.get(dossier_of(&patient)).acting_as(&user).await;
    let zip = String::from_utf8_lossy(response.bytes()).into_owned();

    assert!(zip.contains("Diferente do arquivo registrado na assinatura."));
    assert!(zip.contains("Arquivo não encontrado no armazenamento."));
    assert!(zip.contains("O PDF original não foi arquivado na época."));

    Ok(())
}

#[laravel::test(app = on_cloudflare)]
async fn an_archived_patient_still_has_a_dossier(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with("api.cloudflare.com/*", printed())
        .prevent_stray_requests();
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().archived() { user: &user }).await?;

    app.get(dossier_of(&patient)).acting_as(&user).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn another_professional_cannot_download_a_dossier(app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;

    app.get(dossier_of(&patient))
        .acting_as(&User::factory().create().await?)
        .await
        .assert_not_found();
    app.get(dossier_of(&patient)).await.assert_redirect();

    Ok(())
}
