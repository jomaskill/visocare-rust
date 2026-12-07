use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::patients::agreements::anamnese;
use crate::models::GuardianRelationship;
use crate::support::signatures::electronic_means_terms;
use crate::support::signing_page::{self, Completion, DOWNLOAD_TTL_MINUTES, Progress, SigningLink, Step, Subject};
use crate::support::{legal_time, patient_agreements};

pub mod answers;
pub mod guardian;
pub mod identity;
pub mod signature;

/// The page a signing link opens, at whichever step the signer has reached
/// on it. Nothing here is signed yet: each step posts to its own signed
/// endpoint, minted for this link and expiring with it.
pub async fn show(
    Params((document_type, model_id)): Params<(String, String)>,
    session: Session,
    request: Request,
) -> laravel::Result<Page> {
    let fingerprint = signing_page::fingerprint_of(&request);
    let expires = signing_page::query_param(&request, "expires").and_then(|expires| expires.parse().ok());
    let link = signing_page::open(&document_type, &model_id, fingerprint, expires).await?;
    let progress = Progress::of(&session, &link.fingerprint);

    let completion = Completion::of(&session, &link.fingerprint);
    let step = match completion {
        Some(_) => Step::Complete,
        None => signing_page::step(&link, &progress)?,
    };

    head::merge(Head::new().title("Assinar Termo").hidden_from_robots());

    let patient = &link.patient;
    let challenged = signing_page::challenged_fields(patient);
    let missing = patient.missing_challenge_fields();

    let preview = match step {
        Step::Signature => Some(link.preview(progress.answers.as_ref())?),
        _ => None,
    };

    // The signer's own answers, so going back to the questionnaire starts
    // from them rather than from blank...
    let answers = match step {
        Step::Signature => progress.answers.clone(),
        _ => None,
    };

    let subtitle = match &link.subject {
        Subject::Procedure(procedure) => Some(procedure.category.label()),
        _ => link.document.hint(),
    };

    let completed_at = match completion {
        Some(_) => Some(patient_agreements::signed_on(laravel::now().timestamp())?),
        None => None,
    };

    Ok(inertia::render(
        "signatures/Sign",
        props! {
            step,
            document => props! {
                "type" => link.document.segment(),
                title => link.document.title(),
                subtitle => subtitle,
            },
            answers,
            diseases => anamnese::DISEASES,
            patient => props! {
                name => patient.name.clone(),
            },
            professional => props! {
                name => link.professional.name.clone(),
                registration => link.professional.professional_registration(),
            },
            identity => props! {
                mode => signing_page::identity_mode(patient),
                challenged => challenged,
                declaresContractData => !patient.has_contract_data(),
                declaresBirthDate => missing.contains(&"birth_date"),
            },
            guardian => props! {
                name => patient.guardian_name.clone().unwrap_or_default(),
                cpf => patient.guardian_cpf.clone().unwrap_or_default(),
                relationship => patient.guardian_relationship,
            },
            relationships => relationships(),
            preview,
            electronicTerms => electronic_means_terms::CURRENT_TEXT,
            dateLine => legal_time::date_line(laravel::now().timestamp())?,
            actions => actions(&link, step)?,
            downloadUrl => completion.map(|completion| completion.download_url),
            downloadTtlMinutes => DOWNLOAD_TTL_MINUTES,
            completedAt => completed_at,
        },
    ))
}

/// The endpoint each open step posts to, signed for this link: the
/// fingerprint travels as a parameter the signature covers, and the URL
/// stops working when the link does.
fn actions(link: &SigningLink, step: Step) -> laravel::Result<Value> {
    if matches!(
        step,
        Step::Revoked | Step::AlreadySigned | Step::ProfessionalSignatureMissing | Step::BlockedMinor | Step::Complete
    ) {
        return Ok(Value::Null);
    }

    Ok(json!({
        "identity": action_url(identity::store, link)?,
        "guardian": action_url(guardian::store, link)?,
        "answers": action_url(answers::store, link)?,
        "signature": action_url(signature::store, link)?,
    }))
}

fn action_url<H, T>(handler: H, link: &SigningLink) -> laravel::Result<String>
where
    H: laravel::routing::RouteHandler<T>,
{
    let parameters = vec![
        ("document_type", link.document.segment().to_owned()),
        ("model_id", link.model_id.to_string()),
        ("link", link.fingerprint.clone()),
    ];

    match link.expires_at {
        Some(expires_at) => laravel::url::temporary_signed_route(handler, expires_at, parameters),
        None => laravel::url::signed_route(handler, parameters),
    }
}

fn relationships() -> Value {
    let relationships = [
        GuardianRelationship::Mae,
        GuardianRelationship::Pai,
        GuardianRelationship::Tutor,
        GuardianRelationship::Curador,
        GuardianRelationship::Outro,
    ];

    json!(
        relationships.map(|relationship| json!({ "value": relationship, "label": capitalized(relationship.label()) }))
    )
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();

    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The link a step endpoint was signed for, resolved again on every post.
async fn resume(document_type: &str, model_id: &str, request: &Request) -> laravel::Result<SigningLink> {
    let fingerprint = signing_page::query_param(request, "link").ok_or_else(|| laravel::abort(403))?;
    let expires = signing_page::query_param(request, "expires").and_then(|expires| expires.parse().ok());

    let link = signing_page::open(document_type, model_id, fingerprint, expires).await?;

    // A contract still missing the professional's signature resolves, so the
    // signature step can send the signer back to the page that says so.
    laravel::abort_unless(
        matches!(
            link.status,
            signing_page::LinkStatus::Open | signing_page::LinkStatus::ProfessionalSignatureMissing
        ),
        403,
    )?;

    Ok(link)
}

/// The step a post may only arrive at; anything else is a client skipping
/// ahead.
fn expect_step(link: &SigningLink, progress: &Progress, expected: Step) -> laravel::Result<()> {
    laravel::abort_unless(signing_page::step(link, progress)? == expected, 403)
}
