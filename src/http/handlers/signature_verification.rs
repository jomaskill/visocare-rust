use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{IdentityChallengeOutcome, PatientErasure, ProcedureCategory, SignatureEvent, SignatureProvenance};
use crate::support::legal_time;
use crate::support::signatures::{archiver, verification_code};

/// The public face of the evidence trail: what a third party (a lawyer, a
/// judge, the patient) can check about a signed document without an account.
///
/// Discloses enough to prove the signature and nothing more. Health data, the
/// questionnaire answers, the signature image, the full CPF and the document
/// itself never leave here: proving a signature must not become a way to read
/// a medical record (LGPD art. 11).
pub async fn show(Params(code): Params<String>) -> laravel::Result<Response> {
    let code = verification_code::normalize(&code);

    let Some(event) = SignatureEvent::query()
        .with(SignatureEvent::user)
        .filter(SignatureEvent::verification_code.eq(code.as_str()))
        .first()
        .await?
    else {
        return missing(&code).await;
    };

    // One printed code surfaces every signer of that document...
    let signers = SignatureEvent::query()
        .with(SignatureEvent::identity_attested_by)
        .filter(SignatureEvent::signable_type.eq(event.signable_type.as_str()))
        .filter(SignatureEvent::signable_id.eq(event.signable_id))
        .filter(SignatureEvent::document_sha256.eq(event.document_sha256.as_str()))
        .order_by(SignatureEvent::signed_at)
        .order_by(SignatureEvent::id)
        .get()
        .await?
        .iter()
        .map(signer)
        .collect::<laravel::Result<Vec<_>>>()?;

    let intact = archiver::verify(&event).await?;

    head::merge(Head::new().title("Verificação de assinatura").hidden_from_robots());

    Ok(inertia::render(
        "signatures/Verify",
        props! {
            intact,
            caveat => caveat(&event),
            document => document(&event)?,
            signers,
            acceptedTerms => event.accepted_terms_text.as_ref().map(|text| AcceptedTerms {
                version: event.accepted_terms_version.clone(),
                text: text.clone(),
            }),
            sha256 => &event.document_sha256,
        },
    )
    .into_response())
}

/// A document destroyed after its retention period is not the same thing as a
/// code that never existed, and the holder of the paper deserves the true
/// answer.
async fn missing(code: &str) -> laravel::Result<Response> {
    if PatientErasure::covers_code(code).await? {
        head::merge(Head::new().title("Documento eliminado").hidden_from_robots());

        return Ok((StatusCode::GONE, inertia::render("signatures/Erased", ())).into_response());
    }

    head::merge(Head::new().title("Documento não encontrado").hidden_from_robots());

    Ok((StatusCode::NOT_FOUND, inertia::render("signatures/NotFound", ())).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    label: String,
    formatted_code: String,
    signed_at: String,
    signed_at_utc: String,
    version: String,
    byte_size: String,
    professional: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Signer {
    name: String,
    role: &'static str,
    cpf: Option<String>,
    registry: Option<String>,
    channel: &'static str,
    identity: &'static str,
    represented_name: Option<String>,
    guardian_relationship: Option<&'static str>,
    attested_by: Option<String>,
    identity_document: Option<&'static str>,
    ip_address: Option<String>,
    signed_at: String,
    signed_at_utc: String,
}

#[derive(Serialize)]
struct AcceptedTerms {
    version: Option<String>,
    text: String,
}

fn document(event: &SignatureEvent) -> laravel::Result<Document> {
    Ok(Document {
        label: document_label(event),
        formatted_code: event.formatted_verification_code(),
        signed_at: legal_time::legal(event.signed_at)?,
        signed_at_utc: utc(event.signed_at),
        version: event.document_version.clone(),
        byte_size: thousands(event.document_byte_size),
        professional: event.user.as_ref().map(|user| match user.professional_registration() {
            Some(registration) => format!("{} — {registration}", user.name),
            None => user.name.clone(),
        }),
    })
}

fn signer(event: &SignatureEvent) -> laravel::Result<Signer> {
    Ok(Signer {
        name: event.masked_signer_name(),
        role: event.signer_role.label(),
        cpf: event.masked_cpf(),
        registry: event.formatted_signer_registry(),
        channel: event.signing_channel.label(),
        identity: event.identity_challenge.label(),
        represented_name: event.masked_represented_name(),
        guardian_relationship: event.guardian_relationship.map(|relationship| relationship.label()),
        attested_by: event.identity_attested_by.as_ref().map(|user| user.name.clone()),
        identity_document: event.identity_document_type.map(|kind| kind.label()),
        ip_address: event.ip_address.clone(),
        signed_at: legal_time::legal(event.signed_at)?,
        signed_at_utc: utc(event.signed_at),
    })
}

/// Why the record falls short of an advanced signature, when it does.
fn caveat(event: &SignatureEvent) -> Option<String> {
    if event.is_advanced() {
        return None;
    }

    Some(if event.provenance == SignatureProvenance::Backfilled {
        format!(
            "Registro de evidências criado retroativamente em {}; documento anterior à implantação da assinatura eletrônica avançada. O resumo criptográfico comprova que o arquivo não mudou desde essa data, e não desde a assinatura.",
            event
                .created_at
                .map(|created| created.strftime("%d/%m/%Y").to_string())
                .unwrap_or_default(),
        )
    } else if event.identity_challenge == IdentityChallengeOutcome::Declared {
        "A identificação foi declarada pelo próprio signatário, sem conferência contra dados previamente cadastrados."
            .to_owned()
    } else {
        "Este registro não reúne todos os elementos da assinatura eletrônica avançada.".to_owned()
    })
}

fn document_label(event: &SignatureEvent) -> String {
    if event.document_type == "procedure" {
        let category = event
            .document_subtype
            .as_deref()
            .and_then(|subtype| serde_json::from_value::<ProcedureCategory>(subtype.into()).ok());

        return match category {
            Some(category) => format!("Termo de Consentimento — {}", category.label()),
            None => "Termo de Consentimento".to_owned(),
        };
    }

    match event.document_type.as_str() {
        "image_authorization" => "Autorização de Uso de Imagem",
        "anamnese" => "Anamnese",
        "contrato_prestacao_servicos" => "Contrato de Prestação de Serviços",
        "contrato_pagamento_antecipado" => "Contrato com Pagamento Antecipado",
        "desistencia_interrupcao" => "Desistência / Interrupção de Tratamento",
        other => other,
    }
    .to_owned()
}

/// `2026-09-07T22:30:15Z`, the form that cannot be misread.
fn utc(moment: Timestamp) -> String {
    moment.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// `1.234.567`, as `number_format($n, 0, ',', '.')` prints it.
fn thousands(number: i32) -> String {
    let digits = number.unsigned_abs().to_string();
    let mut grouped = String::new();

    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }

    if number < 0 { format!("-{grouped}") } else { grouped }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_sizes_are_grouped_in_thousands() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000), "1.000");
        assert_eq!(thousands(1_234_567), "1.234.567");
    }
}
