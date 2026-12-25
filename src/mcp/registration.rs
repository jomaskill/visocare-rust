use laravel::model::update;
use laravel::validation::{Validate, ValidationError};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};

use super::error::ToolError;
use super::writes::Written;
use super::{Subject, VisoCare, agenda, documents, patients};
use crate::actions::patients as actions;
use crate::http::handlers::patients::PatientDetails;
use crate::models::{Patient, User};
use crate::support::address::Uf;
use crate::support::{cep, identity, signing_links};

/// What the call log names the record these tools write.
const RECORD_TYPE: &str = "patient";

#[derive(Deserialize, JsonSchema)]
pub struct CreatePatient {
    /// Full name, as the professional gave it.
    pub name: String,
    /// With the area code.
    pub phone: Option<String>,
    #[serde(flatten)]
    pub identity: Identity,
    /// True only after the professional was shown the patients with a similar
    /// name and said this is somebody else.
    #[serde(default)]
    pub is_somebody_else: bool,
    /// A random UUID, new for each patient. Send the same one again only to
    /// retry a call whose answer never came.
    pub request_key: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct CompletePatientIdentity {
    /// The id search_patients or get_agenda gave.
    pub patient_id: i64,
    /// The patient's full name as the tool that gave the id returned it. The
    /// call is refused when it isn't the name of that patient.
    pub patient_name: String,
    #[serde(flatten)]
    pub identity: Identity,
}

/// What signing links and the service contract identify the patient by. Leave
/// out whatever the professional did not give.
#[derive(Deserialize, JsonSchema)]
pub struct Identity {
    pub cpf: Option<String>,
    /// YYYY-MM-DD.
    pub birth_date: Option<String>,
    pub cep: Option<String>,
    /// The street, without the number.
    pub logradouro: Option<String>,
    pub numero: Option<String>,
    pub complemento: Option<String>,
    pub bairro: Option<String>,
    pub cidade: Option<String>,
    pub uf: Option<Uf>,
}

#[derive(Serialize, JsonSchema)]
pub struct CreatedPatient {
    pub patient_id: i64,
    /// Whether an earlier call with this request_key had added the patient
    /// already, so this one added nothing.
    pub already_created: bool,
    pub patient_name: String,
    /// What the record lacks before a signing link can be sent: cpf, birth_date.
    pub missing_for_links: Vec<&'static str>,
    /// Terms the patient signs before the first visit and hasn't yet.
    pub pending_terms: Vec<&'static str>,
}

#[derive(Serialize, JsonSchema)]
pub struct CompletedPatient {
    pub patient_id: i64,
    pub patient_name: String,
    /// The fields this call filled in. Empty when all of them already held
    /// the values sent.
    pub added: Vec<&'static str>,
    /// What the record still lacks before a signing link can be sent.
    pub missing_for_links: Vec<&'static str>,
    /// What the record still lacks before a service contract can be prepared.
    pub missing_for_contract: Vec<&'static str>,
}

pub async fn create(server: &VisoCare, tool: &str, request: CreatePatient) -> Result<CreatedPatient, ToolError> {
    let user = &server.caller.user;
    let details = details(request.name, request.phone, request.identity).await?;

    // Read before looking for an earlier call, so that a retry never takes
    // the patient it added itself for somebody similar.
    let has_similar = !request.is_somebody_else && similar_exists(user, &details.name).await?;
    let write = server.write(tool, &request.request_key, RECORD_TYPE, None).await?;

    if has_similar && write.earlier().is_none() {
        return Err(ToolError::refused(
            "similar_patient_exists",
            "A patient with a similar name exists. Find them with search_patients, by first name if the full one \
             finds nobody, and ask the professional whether it is the same person. Send is_somebody_else as true \
             only if it is not.",
        ));
    }

    let name = details.name.clone();
    let written = write
        .save(async { Ok(actions::register(user, details).await?.id) })
        .await?;
    server.concerns(Subject::Patient(written.id()));

    let patient = patients::owned(user, written.id()).await?;

    if patients::folded(&patient.name) != patients::folded(&name) {
        return Err(ToolError::key_used());
    }

    Ok(CreatedPatient {
        patient_id: patient.id,
        already_created: matches!(written, Written::Before(_)),
        missing_for_links: missing_for_links(&patient),
        pending_terms: documents::pending_terms(&patient).await?,
        patient_name: patient.name,
    })
}

pub async fn complete(
    server: &VisoCare,
    tool: &str,
    request: CompletePatientIdentity,
) -> Result<CompletedPatient, ToolError> {
    let user = &server.caller.user;
    let mut patient = patients::named(user, request.patient_id, &request.patient_name).await?;
    let write = server.change(tool, RECORD_TYPE, patient.id);

    let given = details(patient.name.clone(), None, request.identity).await?;
    let added = additions(&patient, &given)?;

    if !added.is_empty() {
        write.save(fill_in(&mut patient, &given, &added)).await?;
    }

    Ok(CompletedPatient {
        patient_id: patient.id,
        added,
        missing_for_links: missing_for_links(&patient),
        missing_for_contract: patient.missing_contract_fields(),
        patient_name: patient.name,
    })
}

/// Reads the patient again under a lock, as someone may have filled the same
/// fields in on the patient's page since.
async fn fill_in(patient: &mut Patient, given: &PatientDetails, added: &[&'static str]) -> laravel::Result<i64> {
    *patient = Patient::query()
        .filter(Patient::id.eq(patient.id))
        .lock_for_update()
        .first_or_fail()
        .await?;

    if !additions(patient, given).is_ok_and(|still| still == added) {
        return Err(laravel::Error::msg("the patient changed while being completed"));
    }

    let keep =
        |current: &Option<String>, given: Option<String>| current.clone().filter(|value| !blank(value)).or(given);

    let cpf = keep(&patient.cpf, given.cpf.clone());
    let birth_date = patient.birth_date.or(given.birth_date);
    let cep = keep(&patient.cep, given.cep.clone());
    let logradouro = keep(&patient.logradouro, given.logradouro.clone());
    let numero = keep(&patient.numero, given.numero.clone());
    let complemento = keep(&patient.complemento, given.complemento.clone());
    let bairro = keep(&patient.bairro, given.bairro.clone());
    let cidade = keep(&patient.cidade, given.cidade.clone());
    let uf = keep(&patient.uf, given.uf.map(|uf| uf.code().to_owned()));

    update!(patient {
        cpf: cpf,
        birth_date: birth_date,
        cep: cep,
        logradouro: logradouro,
        numero: numero,
        complemento: complemento,
        bairro: bairro,
        cidade: cidade,
        uf: uf,
    })
    .await?;

    Ok(patient.id)
}

/// The fields given that the record lacks. One that already holds something
/// else is refused: replacing it is done in VisoCare, where the professional
/// sees both.
fn additions(patient: &Patient, given: &PatientDetails) -> Result<Vec<&'static str>, ToolError> {
    let birth_date = patient.birth_date.map(|day| day.to_string());
    let given_birth_date = given.birth_date.map(|day| day.to_string());
    let given_uf = given.uf.map(|uf| uf.code().to_owned());

    let fields = [
        ("cpf", &patient.cpf, &given.cpf),
        ("birth_date", &birth_date, &given_birth_date),
        ("cep", &patient.cep, &given.cep),
        ("logradouro", &patient.logradouro, &given.logradouro),
        ("numero", &patient.numero, &given.numero),
        ("complemento", &patient.complemento, &given.complemento),
        ("bairro", &patient.bairro, &given.bairro),
        ("cidade", &patient.cidade, &given.cidade),
        ("uf", &patient.uf, &given_uf),
    ];

    if fields.iter().all(|(_, _, given)| given.is_none()) {
        return Err(ToolError::refused(
            "nothing_to_add",
            "Give at least one of the CPF, birth date and address fields.",
        ));
    }

    let mut added = Vec::new();

    for (field, current, given) in fields {
        let Some(given) = given else {
            continue;
        };

        match current.as_deref().filter(|current| !blank(current)) {
            None => added.push(field),
            Some(current) if comparable(field, current) == comparable(field, given) => {}
            Some(_) => {
                return Err(ToolError::refused(
                    "already_on_file",
                    "The record already holds something different in one of these fields, and nothing was saved. \
                     The professional can change it on the patient's page in VisoCare.",
                ));
            }
        }
    }

    Ok(added)
}

/// Older records hold CPFs and CEPs with or without punctuation.
fn comparable(field: &str, value: &str) -> String {
    match field {
        "cpf" | "cep" => identity::digits_of(value),
        _ => patients::folded(value.trim()),
    }
}

/// Checks what was given by the rules of the patient form.
async fn details(name: String, phone: Option<String>, identity: Identity) -> Result<PatientDetails, ToolError> {
    let text = |value: Option<String>| {
        value
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    };

    let details = PatientDetails {
        name: name.trim().to_owned(),
        phone: text(phone),
        cpf: text(identity.cpf).map(|cpf| identity::format(&cpf)),
        birth_date: text(identity.birth_date).as_deref().map(agenda::date).transpose()?,
        cep: text(identity.cep).as_deref().map(formatted_cep).transpose()?,
        logradouro: text(identity.logradouro),
        numero: text(identity.numero),
        complemento: text(identity.complemento),
        bairro: text(identity.bairro),
        cidade: text(identity.cidade),
        uf: identity.uf,
        notes: None,
    };

    let refused = match details.validate().await {
        Ok(()) if details.has_plausible_birth_date() => return Ok(details),
        Ok(()) => "birth_date".to_owned(),
        Err(ValidationError::Invalid(errors)) => errors
            .errors()
            .into_iter()
            .next()
            .map(|(field, _)| field.to_string())
            .unwrap_or_default(),
        Err(ValidationError::Failed(error)) => return Err(error.into()),
    };

    Err(match refused.as_str() {
        "name" => ToolError::refused("invalid_name", "Give the patient's name, of at most 255 characters."),
        "phone" => ToolError::refused("invalid_phone", "The phone takes at most 50 characters."),
        "cpf" => ToolError::refused(
            "invalid_cpf",
            "This CPF is not valid. Ask the professional to check it.",
        ),
        "birth_date" => ToolError::refused(
            "invalid_birth_date",
            "The birth date must be in the past and after 1900.",
        ),
        _ => ToolError::refused("invalid_address", "One of the address fields is too long."),
    })
}

fn formatted_cep(value: &str) -> Result<String, ToolError> {
    let digits =
        cep::digits(value).ok_or_else(|| ToolError::refused("invalid_cep", "A CEP has eight digits, as 01001-000."))?;

    Ok(format!("{}-{}", &digits[..5], &digits[5..]))
}

/// Whether every word of one name is in the other, as in "Camila Souza" and
/// "Camila Souza Lima".
async fn similar_exists(user: &User, name: &str) -> laravel::Result<bool> {
    let name = patients::words(name);
    let within = |some: &[String], all: &[String]| !some.is_empty() && some.iter().all(|word| all.contains(word));

    Ok(Patient::query()
        .filter(Patient::for_user(user))
        .pluck(Patient::name)
        .await?
        .iter()
        .map(|existing| patients::words(existing))
        .any(|existing| within(&name, &existing) || within(&existing, &name)))
}

pub fn missing_for_links(patient: &Patient) -> Vec<&'static str> {
    if signing_links::links_allowed_for(patient) {
        Vec::new()
    } else {
        patient.missing_challenge_fields()
    }
}

fn blank(value: &str) -> bool {
    value.trim().is_empty()
}
