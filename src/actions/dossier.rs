//! "Dossiê": everything the clinic holds that shows what was done to a
//! patient and what they agreed to, in one file to hand to a lawyer.
//!
//! Signed documents go in as the bytes archived at signing, never re-rendered,
//! and each is hashed again on the way out. The index says plainly what is
//! missing or no longer matches: a gap found by the other side is worse.

use laravel::http::Sender;
use laravel::prelude::*;
use laravel::storage;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::http::handlers::patients::prontuario;
use crate::models::{Patient, PatientAgreement, Procedure, ProcedureAgreement, SignatureEvent, User};
use crate::support::chromium::PrintOptions;
use crate::support::signatures::archiver;
use crate::support::storage::PHOTOS;
use crate::support::zip::Archive;
use crate::support::{legal_time, pdf};

/// Files larger than this are refused when read back.
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

pub struct Dossier {
    patient: Patient,
    professional: User,
    generated_at: Timestamp,
    prontuario: Vec<u8>,
    documents: Vec<StoredFile>,
    photos: Vec<StoredFile>,
    unarchived: Vec<Unarchived>,
}

/// A file to copy out of a bucket.
struct StoredFile {
    name: String,
    title: String,
    disk: String,
    path: String,
    /// Recorded at signing, for signed documents.
    expected_sha256: Option<String>,
    signatures: Vec<Signature>,
}

/// Signed before the app archived PDFs, so there are no original bytes.
#[derive(Serialize)]
struct Unarchived {
    title: String,
    signed_at: String,
}

#[derive(Serialize)]
struct Signature {
    name: String,
    role: &'static str,
    cpf: Option<String>,
    registry: Option<String>,
    represented: Option<String>,
    signed_at: String,
    signed_at_utc: String,
    channel: &'static str,
    identity: &'static str,
    ip_address: Option<String>,
    user_agent: Option<String>,
    code: String,
    url: String,
}

/// How a file came out, as the index reports it.
#[derive(Serialize)]
struct Listed {
    name: String,
    title: String,
    sha256: Option<String>,
    expected_sha256: Option<String>,
    /// `None` when there was no hash from signing time to compare to.
    intact: Option<bool>,
    signatures: Vec<Signature>,
}

/// A signed row of either kind.
struct Signed {
    title: String,
    signed_at: Timestamp,
    disk: Option<String>,
    path: Option<String>,
    sha256: Option<String>,
}

impl Dossier {
    /// Prints the prontuário and finds every file, so whatever can fail does
    /// so before the download starts.
    pub async fn gather(patient: Patient, professional: User, generated_at: Timestamp) -> laravel::Result<Self> {
        let procedures = patient
            .procedures()
            .with(Procedure::photos)
            .order_by(Procedure::procedure_date)
            .order_by(Procedure::id)
            .get()
            .await?;
        let ids: Vec<i64> = procedures.iter().map(|procedure| procedure.id).collect();
        let document = prontuario::document(&patient, &ids, &professional, generated_at).await?;
        let prontuario = pdf::html_to_pdf(&document.body, &PrintOptions::document(document.footer)).await?;

        let mut documents = evidenced_documents(&patient).await?;
        let mut unarchived = Vec::new();

        for signed in signed_agreements(&patient).await? {
            let Some(path) = signed.path.filter(|path| !path.trim().is_empty()) else {
                unarchived.push(Unarchived {
                    title: signed.title,
                    signed_at: legal_time::legal(signed.signed_at)?,
                });
                continue;
            };

            if documents.iter().any(|document| document.path == path) {
                continue;
            }

            documents.push(StoredFile {
                name: document_name(documents.len(), &signed.title, signed.signed_at)?,
                title: signed.title,
                // Rows from before the disk was recorded live on the PHP app's default disk.
                disk: signed
                    .disk
                    .filter(|disk| !disk.trim().is_empty())
                    .unwrap_or_else(|| PHOTOS.to_owned()),
                path,
                expected_sha256: signed.sha256,
                signatures: Vec::new(),
            });
        }

        Ok(Self {
            photos: photos(&procedures),
            patient,
            professional,
            generated_at,
            prontuario,
            documents,
            unarchived,
        })
    }

    /// Sends the ZIP one file at a time. The index goes last because it
    /// lists the hash of what was really sent.
    pub async fn send(self, sender: &Sender) -> laravel::Result<()> {
        let local = self.generated_at.in_tz(legal_time::TIMEZONE)?;
        let mut archive = Archive::new(local.datetime());

        let prontuario = Listed {
            name: "prontuario.pdf".to_owned(),
            title: "Prontuário".to_owned(),
            sha256: Some(sha256(&self.prontuario)),
            expected_sha256: None,
            intact: None,
            signatures: Vec::new(),
        };
        add(sender, &mut archive, &prontuario.name, self.prontuario).await?;

        let documents = copy(sender, &mut archive, self.documents).await?;
        let photos = copy(sender, &mut archive, self.photos).await?;

        let index = view(
            "dossier.index",
            json!({
                "patient": { "name": self.patient.name, "cpf": self.patient.cpf },
                "professional": {
                    "name": self.professional.name,
                    "registration": self.professional.professional_registration(),
                },
                "generated_at": legal_time::legal(self.generated_at)?,
                "prontuario": prontuario,
                "documents": documents,
                "unarchived": self.unarchived,
                "photos": photos,
            }),
        )
        .render()?
        .into_string();
        add(sender, &mut archive, "indice.html", index.into_bytes()).await?;

        sender.send(archive.finish()?).await
    }
}

async fn add(sender: &Sender, archive: &mut Archive, name: &str, contents: Vec<u8>) -> laravel::Result<()> {
    sender.send(archive.header(name, &contents)?).await?;
    sender.send(contents).await
}

async fn copy(sender: &Sender, archive: &mut Archive, files: Vec<StoredFile>) -> laravel::Result<Vec<Listed>> {
    let mut listed = Vec::new();

    for file in files {
        let disk = storage::disk(&file.disk)?;
        let mut hash = None;

        if disk.exists(&file.path).await? {
            let contents = disk.get_with_limit(&file.path, MAX_FILE_BYTES).await?.to_vec();
            hash = Some(sha256(&contents));
            add(sender, archive, &file.name, contents).await?;
        }

        listed.push(Listed {
            intact: hash.as_ref().zip(file.expected_sha256.as_ref()).map(|(a, b)| a == b),
            sha256: hash,
            name: file.name,
            title: file.title,
            expected_sha256: file.expected_sha256,
            signatures: file.signatures,
        });
    }

    Ok(listed)
}

fn sha256(contents: &[u8]) -> String {
    hex::encode(Sha256::digest(contents))
}

/// `documentos/02_2026-09-10_anamnese.pdf`
fn document_name(position: usize, title: &str, signed_at: Timestamp) -> laravel::Result<String> {
    Ok(format!(
        "documentos/{:02}_{}_{}.pdf",
        position + 1,
        signed_at.in_tz(legal_time::TIMEZONE)?.date(),
        title.ascii().slug(),
    ))
}

/// Every archived document with recorded evidence, oldest first. The patient
/// and the professional signing the same file are two events and one document.
async fn evidenced_documents(patient: &Patient) -> laravel::Result<Vec<StoredFile>> {
    let events = SignatureEvent::query()
        .filter(SignatureEvent::patient_id.eq(patient.id))
        .order_by(SignatureEvent::signed_at)
        .order_by(SignatureEvent::id)
        .get()
        .await?;
    let mut documents: Vec<StoredFile> = Vec::new();

    for event in events {
        let signature = signature(&event)?;

        if let Some(document) = documents
            .iter_mut()
            .find(|document| document.disk == event.storage_disk && document.path == event.storage_path)
        {
            document.signatures.push(signature);
            continue;
        }

        let title = event.document_label();

        documents.push(StoredFile {
            name: document_name(documents.len(), &title, event.signed_at)?,
            title,
            disk: event.storage_disk,
            path: event.storage_path,
            expected_sha256: Some(event.document_sha256),
            signatures: vec![signature],
        });
    }

    Ok(documents)
}

fn signature(event: &SignatureEvent) -> laravel::Result<Signature> {
    Ok(Signature {
        name: event.signer_name.clone(),
        role: event.signer_role.label(),
        cpf: event.signer_cpf.clone(),
        registry: event.formatted_signer_registry(),
        represented: event.represented_name.clone(),
        signed_at: legal_time::legal(event.signed_at)?,
        signed_at_utc: legal_time::iso(event.signed_at),
        channel: event.signing_channel.label(),
        identity: event.identity_challenge.label(),
        ip_address: event.ip_address.clone(),
        user_agent: event.user_agent.clone(),
        code: event.formatted_verification_code(),
        url: archiver::verification_url(&event.verification_code),
    })
}

/// Every signed agreement and consent term, replaced versions included.
async fn signed_agreements(patient: &Patient) -> laravel::Result<Vec<Signed>> {
    let agreements = PatientAgreement::query()
        .filter(PatientAgreement::patient_id.eq(patient.id))
        .order_by(PatientAgreement::id)
        .get()
        .await?;
    let consents = ProcedureAgreement::query()
        .with(ProcedureAgreement::procedure)
        .filter(ProcedureAgreement::procedure.exists_where(Procedure::patient_id.eq(patient.id)))
        .order_by(ProcedureAgreement::id)
        .get()
        .await?;

    let agreements = agreements.into_iter().filter_map(|agreement| {
        Some(Signed {
            title: agreement.kind.label().to_owned(),
            signed_at: agreement.signed_at?,
            disk: agreement.storage_disk,
            path: agreement.storage_path,
            sha256: agreement.document_sha256,
        })
    });
    let consents = consents.into_iter().filter_map(|consent| {
        Some(Signed {
            title: format!("Termo de Consentimento — {}", consent.procedure.category.label()),
            signed_at: consent.signed_at?,
            disk: consent.storage_disk,
            path: consent.storage_path,
            sha256: consent.document_sha256,
        })
    });

    Ok(agreements.chain(consents).collect())
}

/// `fotos/2026-09-10_procedimento-12_antes_34.jpg`
fn photos(procedures: &[Procedure]) -> Vec<StoredFile> {
    procedures
        .iter()
        .flat_map(|procedure| {
            let mut photos: Vec<_> = procedure.photos.iter().collect();
            photos.sort_by_key(|photo| photo.id);

            photos.into_iter().map(move |photo| StoredFile {
                name: format!(
                    "fotos/{}_procedimento-{}_{}_{}.jpg",
                    procedure.procedure_date,
                    procedure.id,
                    photo.label.value(),
                    photo.id
                ),
                title: format!(
                    "{} — {}, {}",
                    procedure.title,
                    photo.label.label(),
                    procedure.procedure_date.strftime("%d/%m/%Y")
                ),
                disk: PHOTOS.to_owned(),
                path: photo.storage_path.clone(),
                expected_sha256: None,
                signatures: Vec::new(),
            })
        })
        .collect()
}
