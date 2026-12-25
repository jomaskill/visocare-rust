use laravel::time::Timestamp;
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};

use super::documents::{self, ConsentedProcedure};
use super::error::ToolError;
use super::{VisoCare, patients, registration};
use crate::models::Patient;
use crate::support::legal_time::TIMEZONE;
use crate::support::signing_links::{self, INCOMPLETE_CADASTRO_NOTICE};

#[derive(Deserialize, JsonSchema)]
pub struct CreateSigningLinks {
    /// The id search_patients or get_agenda gave.
    pub patient_id: i64,
    /// The patient's name, so the professional can read whom this is about.
    pub patient_name: String,
    /// Leave it out for every pending consent term. With it, the only consent
    /// term included is this procedure's.
    pub procedure_id: Option<i64>,
}

#[derive(Serialize, JsonSchema)]
pub struct SigningLinks {
    pub patient_id: i64,
    pub patient_name: String,
    /// One per pending document. Empty when nothing is left to sign here.
    pub links: Vec<SigningLink>,
    /// Contracts waiting for a signature, whose links are sent from the
    /// patient's page in VisoCare.
    pub contracts_not_included: Vec<&'static str>,
    /// What the professional should know before sending the links.
    pub warning: Option<&'static str>,
}

#[derive(Serialize, JsonSchema)]
pub struct SigningLink {
    pub title: &'static str,
    /// The procedure a consent term is for.
    pub procedure: Option<ConsentedProcedure>,
    pub url: String,
    /// When the link stops working, as YYYY-MM-DD HH:MM.
    pub valid_until: String,
}

struct Unsigned {
    title: &'static str,
    document_type: &'static str,
    model_id: i64,
    procedure: Option<ConsentedProcedure>,
}

pub async fn create(server: &VisoCare, tool: &str, request: CreateSigningLinks) -> Result<SigningLinks, ToolError> {
    let caller = &server.caller;
    let patient = patients::named(&caller.user, request.patient_id, &request.patient_name).await?;
    let unsigned = unsigned(&patient, request.procedure_id).await?;

    if !unsigned.is_empty() {
        refuse_missing_data(&patient)?;
    }

    let mut links = Vec::new();

    server
        .change(tool, "patient", patient.id)
        .save(async {
            for document in unsigned {
                links.push(link(server, &patient, document).await?);
            }

            Ok(patient.id)
        })
        .await?;

    Ok(SigningLinks {
        patient_id: patient.id,
        contracts_not_included: documents::contracts(&patient)
            .await?
            .into_iter()
            .filter(|contract| contract.signed_at.is_none())
            .map(|contract| contract.kind.label())
            .collect(),
        warning: (!links.is_empty() && !patient.can_be_challenged()).then_some(INCOMPLETE_CADASTRO_NOTICE),
        patient_name: patient.name,
        links,
    })
}

async fn unsigned(patient: &Patient, procedure_id: Option<i64>) -> Result<Vec<Unsigned>, ToolError> {
    let mut consents = documents::consents(patient).await?;

    if let Some(id) = procedure_id {
        consents.retain(|(procedure, _)| procedure.id == id);

        if consents.is_empty() {
            return Err(ToolError::refused(
                "no_consent_term",
                "This patient has no procedure with this id that needs a consent term. See get_patient_documents.",
            ));
        }
    }

    let terms = documents::unsigned_terms(patient)
        .await?
        .into_iter()
        .map(|kind| Unsigned {
            title: kind.label(),
            document_type: kind.print_type(),
            model_id: patient.id,
            procedure: None,
        });
    let consents = consents
        .into_iter()
        .filter(|(_, signed_at)| signed_at.is_none())
        .map(|(procedure, _)| Unsigned {
            title: documents::CONSENT_TERM,
            document_type: "procedure",
            model_id: procedure.id,
            procedure: Some(ConsentedProcedure::of(&procedure)),
        });

    Ok(terms.chain(consents).collect())
}

fn refuse_missing_data(patient: &Patient) -> Result<(), ToolError> {
    let message = match registration::missing_for_links(patient)[..] {
        [] => return Ok(()),
        ["cpf"] => "A signing link needs the patient's CPF on file. Ask for it, or have it typed into VisoCare.",
        ["birth_date"] => "A signing link needs the patient's birth date on file. Ask the professional for it.",
        _ => {
            "A signing link needs the patient's CPF and birth date on file. Ask for them, or have them typed into \
             VisoCare."
        }
    };

    Err(ToolError::refused("missing_data_for_links", message))
}

/// The live link when there is one, as the share buttons do. How it reaches
/// the patient is not recorded, since only the professional knows.
async fn link(server: &VisoCare, patient: &Patient, document: Unsigned) -> laravel::Result<SigningLink> {
    let Unsigned {
        title,
        document_type,
        model_id,
        procedure,
    } = document;

    let (url, expires_at) = match signing_links::latest_active(patient.id, document_type, model_id).await? {
        Some(live) => (live.signed_url()?, live.expires_at),
        None => {
            let caller = &server.caller;
            let (issued, url) =
                signing_links::issue(&caller.user, patient, document_type, model_id, &caller.origin).await?;

            (url, issued.expires_at)
        }
    };

    Ok(SigningLink {
        title,
        procedure,
        url,
        valid_until: moment(expires_at)?,
    })
}

fn moment(moment: Timestamp) -> laravel::Result<String> {
    Ok(moment.in_tz(TIMEZONE)?.strftime("%Y-%m-%d %H:%M").to_string())
}
