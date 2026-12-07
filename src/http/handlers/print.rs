//! `/print/{type}/{id}`: a patient document or procedure term as a PDF.
//!
//! A signed document is served as the exact bytes archived when it was
//! signed, since a re-render would read the patient record as it stands now
//! and silently change what was signed. Rows signed before archiving existed
//! re-render from their stored signature; unsigned documents, and any
//! `?blank=1`, print as a form filled in by hand.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::storage;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::models::{Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureAgreement, User};
use crate::support::pdf::PdfRenderer;
use crate::support::{legal_time, patient_agreements, procedure_agreements};

const LAYOUT: &str = "agreements.layout";

/// The fill-by-hand anamnese; the signed one mirrors the digital template.
const BLANK_ANAMNESE_VIEW: &str = "agreements.patient.anamnese-print";

/// Authorizations given under the old blanket wording reprint in it.
const LEGACY_IMAGE_AUTHORIZATION_VIEW: &str = "agreements.patient.image-authorization-legacy";

/// Archived documents larger than this are refused when read back.
const MAX_DOCUMENT_BYTES: u64 = 64 * 1024 * 1024;

#[laravel::query]
pub struct PrintOptions {
    pub blank: Option<String>,
    /// Reaches a specific version; without it the current one prints.
    pub agreement: Option<i64>,
}

impl PrintOptions {
    /// Read as Laravel's `$request->boolean()` reads it.
    fn forces_blank(&self) -> bool {
        self.blank
            .as_deref()
            .is_some_and(|blank| matches!(blank.to_lowercase().as_str(), "1" | "true" | "on" | "yes"))
    }

    fn agreement_id(&self) -> Option<i64> {
        self.agreement.filter(|id| *id != 0)
    }
}

/// Either kind of signed row, as far as printing it goes.
struct Signed<'a> {
    signature_data: Option<&'a str>,
    signed_at: Option<Timestamp>,
    storage_disk: Option<&'a str>,
    storage_path: Option<&'a str>,
    document_sha256: Option<&'a str>,
}

impl<'a> From<&'a PatientAgreement> for Signed<'a> {
    fn from(agreement: &'a PatientAgreement) -> Self {
        Self {
            signature_data: agreement.signature_data.as_deref(),
            signed_at: agreement.signed_at,
            storage_disk: agreement.storage_disk.as_deref(),
            storage_path: agreement.storage_path.as_deref(),
            document_sha256: agreement.document_sha256.as_deref(),
        }
    }
}

impl<'a> From<&'a ProcedureAgreement> for Signed<'a> {
    fn from(agreement: &'a ProcedureAgreement) -> Self {
        Self {
            signature_data: agreement.signature_data.as_deref(),
            signed_at: agreement.signed_at,
            storage_disk: agreement.storage_disk.as_deref(),
            storage_path: agreement.storage_path.as_deref(),
            document_sha256: agreement.document_sha256.as_deref(),
        }
    }
}

impl Signed<'_> {
    /// Signed documents print with their stored signature and real dates.
    fn renders_signed_copy(&self, forces_blank: bool) -> bool {
        !forces_blank && self.signed_at.is_some() && is_filled(self.signature_data)
    }

    /// Rows signed before archiving existed have no archive to serve.
    fn has_archive(&self) -> bool {
        is_filled(self.document_sha256) && is_filled(self.storage_path)
    }
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params((kind, model_id)): Params<(String, String)>,
    Query(options): Query<PrintOptions>,
) -> laravel::Result<Response> {
    let Ok(model_id) = model_id.parse::<i64>() else {
        return Err(laravel::abort(404));
    };

    if kind == "procedure" {
        return print_procedure(&user, model_id, &options).await;
    }

    let Some(kind) = patient_document(&kind) else {
        return Err(laravel::abort(404));
    };

    print_patient_document(&user, kind, model_id, &options).await
}

async fn print_patient_document(
    user: &User,
    kind: PatientAgreementType,
    patient_id: i64,
    options: &PrintOptions,
) -> laravel::Result<Response> {
    let patient = Patient::query()
        .filter(Patient::for_user(user))
        .filter(Patient::id.eq(patient_id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    let agreement = select_agreement(&patient, kind, options.agreement_id()).await?;
    let signed_row = agreement.as_ref().map(Signed::from);
    let signed = signed_row
        .as_ref()
        .is_some_and(|row| row.renders_signed_copy(options.forces_blank()));
    let filename = format!("{}_{}.pdf", kind.filename_prefix(), patient.name.ascii().slug());

    if signed
        && let Some(row) = &signed_row
        && let Some(archived) = archived_copy(row, &filename).await?
    {
        return Ok(archived);
    }

    let form_data = agreement
        .as_ref()
        .and_then(|agreement| agreement.form_data.clone())
        .filter(|form_data| !form_data.is_null());

    let view = match kind {
        PatientAgreementType::Anamnese if !signed => BLANK_ANAMNESE_VIEW,
        PatientAgreementType::ImageAuthorization if signed && form_data.is_none() => LEGACY_IMAGE_AUTHORIZATION_VIEW,
        other => other.document_view(),
    };

    let mut data = patient_agreements::document_data(&patient, user, form_data.as_ref().unwrap_or(&json!({})));
    fill_print_data(&mut data, signed_row.as_ref(), signed)?;

    // The blank prepaid contract is signed by hand at the table, so it prints an empty line...
    if kind == PatientAgreementType::ContratoPagamentoAntecipado {
        data["professional_signature"] = if signed {
            json!(user.signature_data)
        } else {
            Value::Null
        };
    }

    rendered(view, data, &filename).await
}

async fn print_procedure(user: &User, procedure_id: i64, options: &PrintOptions) -> laravel::Result<Response> {
    let procedure = Procedure::find(procedure_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let patient = Patient::query()
        .filter(Patient::for_user(user))
        .filter(Patient::id.eq(procedure.patient_id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    let Some(view) = procedure_agreements::document_view(procedure.category) else {
        return Err(laravel::abort(404));
    };

    let agreement = match options.agreement_id() {
        None => procedure_agreements::current(&procedure).await?,
        Some(id) => Some(
            ProcedureAgreement::query()
                .filter(ProcedureAgreement::procedure_id.eq(procedure.id))
                .filter(ProcedureAgreement::id.eq(id))
                .first()
                .await?
                .ok_or_else(|| laravel::abort(404))?,
        ),
    };

    let signed_row = agreement.as_ref().map(Signed::from);
    let signed = signed_row
        .as_ref()
        .is_some_and(|row| row.renders_signed_copy(options.forces_blank()));
    let filename = format!(
        "termo_{}_{}.pdf",
        procedure.category.value(),
        patient.name.ascii().slug()
    );

    if signed
        && let Some(row) = &signed_row
        && let Some(archived) = archived_copy(row, &filename).await?
    {
        return Ok(archived);
    }

    let mut data = procedure_agreements::document_data(&procedure, &patient, user);
    data["procedure"]["date"] = json!(procedure.procedure_date.strftime("%d/%m/%Y").to_string());
    fill_print_data(&mut data, signed_row.as_ref(), signed)?;

    rendered(view, data, &filename).await
}

/// The type segment the agreement pages link with.
fn patient_document(kind: &str) -> Option<PatientAgreementType> {
    [
        PatientAgreementType::Anamnese,
        PatientAgreementType::ImageAuthorization,
        PatientAgreementType::ContratoPrestacaoServicos,
        PatientAgreementType::ContratoPagamentoAntecipado,
        PatientAgreementType::DesistenciaInterrupcao,
    ]
    .into_iter()
    .find(|candidate| candidate.print_type() == kind)
}

/// The current version, or the one `?agreement=` names: superseded versions
/// stay printable, and a patient holding several prepaid contracts prints a
/// chosen one.
async fn select_agreement(
    patient: &Patient,
    kind: PatientAgreementType,
    agreement_id: Option<i64>,
) -> laravel::Result<Option<PatientAgreement>> {
    let Some(id) = agreement_id else {
        return PatientAgreement::current(patient, kind).await;
    };

    PatientAgreement::query()
        .filter(PatientAgreement::patient_id.eq(patient.id))
        .filter(PatientAgreement::kind.eq(kind))
        .filter(PatientAgreement::id.eq(id))
        .first()
        .await?
        .map(Some)
        .ok_or_else(|| laravel::abort(404))
}

/// What a re-render adds on the signed-document layout: the signature and
/// real dates of a signed copy, or blank dates and an empty signature line.
fn fill_print_data(data: &mut Value, row: Option<&Signed<'_>>, signed: bool) -> laravel::Result<()> {
    let signed_at = row
        .and_then(|row| row.signed_at)
        .unwrap_or_else(|| laravel::now().timestamp());

    data["agreement_layout"] = json!(LAYOUT);
    data["blank_dates"] = json!(!signed);
    data["signature_data"] = match (signed, row) {
        (true, Some(row)) => json!(row.signature_data),
        _ => Value::Null,
    };
    data["signed_at"] = json!(legal_time::legal(signed_at)?);
    // True only when the document should have come from the archive and the object was missing...
    data["regenerated_warning"] = json!(signed && row.is_some_and(Signed::has_archive));

    Ok(())
}

/// Serves the exact bytes that were signed and hashed, or nothing when the
/// row predates archiving or its object is missing, so the caller re-renders.
async fn archived_copy(row: &Signed<'_>, filename: &str) -> laravel::Result<Option<Response>> {
    if !row.has_archive() {
        return Ok(None);
    }

    let disk_name = row
        .storage_disk
        .filter(|disk| !disk.trim().is_empty())
        .unwrap_or(crate::support::storage::DOCUMENTS);
    let path = row.storage_path.unwrap_or_default();
    let disk = storage::disk(disk_name)?;

    if !disk.exists(path).await? {
        tracing::error!(disk = disk_name, path, "Signed document archive missing");

        return Ok(None);
    }

    let contents = disk.get_with_limit(path, MAX_DOCUMENT_BYTES).await?.to_vec();

    Ok(Some(pdf_response(contents, filename)))
}

async fn rendered(view: &str, data: Value, filename: &str) -> laravel::Result<Response> {
    let pdf = laravel::resolve::<PdfRenderer>().await?.render(view, data).await?;

    Ok(pdf_response(pdf, filename))
}

fn pdf_response(contents: Vec<u8>, filename: &str) -> Response {
    contents.with_headers([
        ("content-type", "application/pdf".to_owned()),
        // Health data must not sit in a proxy or browser cache (LGPD art. 46)...
        ("cache-control", "private, no-store, max-age=0".to_owned()),
        ("content-disposition", format!("inline; filename=\"{filename}\"")),
    ])
}

fn is_filled(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.trim().is_empty())
}
