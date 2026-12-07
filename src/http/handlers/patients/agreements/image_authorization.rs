use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidRequest, ValidatesRequest, invalid};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::handlers::patients;
use crate::models::{
    GuardianRelationship, IdentityDocumentType, Patient, PatientAgreement, PatientAgreementType, User,
};
use crate::rules::Cpf;
use crate::support::patient_agreements::{self, AgreementSignature, DocumentAlreadySigned, Guardian};
use crate::support::pdf::PdfRendererUnavailable;
use crate::support::signing_links::Origin;

const KIND: PatientAgreementType = PatientAgreementType::ImageAuthorization;

/// How the images may name the patient.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Identification {
    ComIdentificacao,
    #[default]
    SemIdentificacao,
}

/// How long the authorization lasts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Term {
    Tratamento,
    Anos,
    #[default]
    Revogacao,
}

/// The choices the page previews as they are made, sent with a partial
/// reload.
#[laravel::query]
pub struct Choices {
    #[serde(default)]
    pub allows_divulgacao: bool,
    #[serde(default)]
    pub allows_ensino: bool,
    pub identification: Option<Identification>,
    pub prazo_tipo: Option<Term>,
    pub prazo_anos: Option<String>,
}

/// The signed authorization. Each use is chosen separately: LGPD art. 8º,
/// § 4º voids consent given for generic purposes, and refusing every use is
/// a legitimate outcome.
#[laravel::input]
pub struct SignedAuthorization {
    #[serde(default)]
    pub allows_divulgacao: bool,
    #[serde(default)]
    pub allows_ensino: bool,
    #[validate(
        required.message("Informe como as imagens podem identificar o(a) paciente."),
        invalid = "Escolha uma opção de identificação válida."
    )]
    pub identification: Identification,
    #[validate(
        required.message("Informe por quanto tempo vale a autorização."),
        invalid = "Escolha um prazo válido."
    )]
    pub prazo_tipo: Term,
    #[validate(
        required_if(prazo_tipo, "anos").message("Informe por quantos anos vale a autorização."),
        min_value(1).message("O prazo deve ser de pelo menos 1 ano."),
        max_value(50).message("O prazo deve ser de no máximo 50 anos."),
        invalid = "Informe o prazo em anos inteiros."
    )]
    pub prazo_anos: Option<i32>,
    #[validate(
        required.message("Assine no campo acima para continuar."),
        starts_with("data:image/").message("Assine no campo acima para continuar.")
    )]
    pub signature_data: String,
    #[validate(accepted.message("É necessário aceitar a assinatura eletrônica para assinar o documento."))]
    pub accepted_electronic_terms: bool,
    #[validate(accepted.message("Confirme que conferiu a identidade do signatário para assinar."))]
    pub identity_attested: bool,
    #[validate(invalid = "Escolha um documento da lista.")]
    pub identity_document_type: Option<IdentityDocumentType>,
    #[validate(max_length(255).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub guardian_name: Option<String>,
    #[validate(max_length(14).message("O campo :attribute não deve conter mais de :max caracteres."), Cpf)]
    pub guardian_cpf: Option<String>,
    #[validate(invalid = "Escolha um vínculo da lista.")]
    pub guardian_relationship: Option<GuardianRelationship>,
    #[serde(default)]
    pub replaces_existing: bool,
}

impl ValidatesRequest for SignedAuthorization {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    /// A minor cannot sign for themselves, so the guardian is identified.
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let patient: Patient = request.model("patient").await?;

        if !patient_agreements::requires_guardian(&patient)? {
            return Ok(rules);
        }

        Ok(rules
            .field(
                "guardian_name",
                [Rule::required().message("Informe o nome do responsável legal.")],
            )
            .field(
                "guardian_cpf",
                [Rule::required().message("Informe o CPF do responsável legal.")],
            )
            .field(
                "guardian_relationship",
                [Rule::required().message("Informe o vínculo do responsável com o(a) paciente.")],
            ))
    }
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    Query(choices): Query<Choices>,
) -> laravel::Result<Page> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    head::merge(Head::new().title(KIND.label()).hidden_from_robots());

    let signed_at = PatientAgreement::current(&patient, KIND)
        .await?
        .and_then(|agreement| agreement.signed_at)
        .map(patient_agreements::signed_on)
        .transpose()?;

    let form_data = form_data(
        choices.allows_divulgacao,
        choices.allows_ensino,
        choices.identification.unwrap_or_default(),
        choices.prazo_tipo.unwrap_or_default(),
        choices
            .prazo_anos
            .as_deref()
            .and_then(|years| years.trim().parse().ok()),
    );
    let preview = patient_agreements::preview(KIND, &patient, &user, &form_data)?;

    Ok(inertia::render(
        "patients/agreements/ImageAuthorization",
        props! {
            patient => props! {
                id => patient.id,
                name => patient.name.clone(),
            },
            signedAt => signed_at,
            printUrl => format!("/print/{}/{}", KIND.print_type(), patient.id),
            preview,
            signing => patient_agreements::signing_props(&patient, &user)?,
        },
    ))
}

/// Re-signing is deliberate: `replaces_existing` comes from "Assinar nova
/// via", and the new version supersedes the old one, which stays on record.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut patient: Patient,
    input: ValidRequest<SignedAuthorization>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    let origin = Origin::of(input.request());
    let (input, _) = input.into_parts();

    let guardian = match patient_agreements::requires_guardian(&patient)? {
        true => Some(Guardian {
            name: input.guardian_name.clone().unwrap_or_default(),
            cpf: input.guardian_cpf.clone().unwrap_or_default(),
            relationship: input.guardian_relationship.unwrap_or(GuardianRelationship::Outro),
        }),
        false => None,
    };

    if let Some(guardian) = &guardian {
        patient_agreements::remember_guardian(&mut patient, guardian).await?;
    }

    patient_agreements::guard_professional(&user)?;

    let form_data = form_data(
        input.allows_divulgacao,
        input.allows_ensino,
        input.identification,
        input.prazo_tipo,
        input.prazo_anos,
    );

    let request = patient_agreements::in_clinic_request(
        &patient,
        &user,
        KIND,
        input.signature_data,
        guardian.as_ref(),
        input.identity_document_type,
        &origin,
    );

    let signed = patient_agreements::sign(AgreementSignature {
        kind: KIND,
        request,
        form_data: Some(form_data),
        replaces_existing: input.replaces_existing,
        target_agreement_id: None,
    })
    .await;

    match signed {
        Err(error) if error.is::<DocumentAlreadySigned>() => {
            invalid!(signature_data => "Este documento já foi assinado. Gere uma nova via para assinar novamente.")
        }
        Err(error) if error.is::<PdfRendererUnavailable>() => {
            invalid!(signature_data => "Não foi possível gerar o PDF do documento. A assinatura não foi registrada.")
        }
        signed => signed?,
    };

    inertia::flash("toast", "Termo assinado com sucesso!")?;

    Ok(redirect!(patients::show, &patient))
}

/// The choices as they are printed and stored.
fn form_data(divulgacao: bool, ensino: bool, identification: Identification, term: Term, years: Option<i32>) -> Value {
    json!({
        "finalidades": {
            "divulgacao": divulgacao,
            "ensino": ensino,
        },
        "identificacao": identification,
        "prazo": {
            "tipo": term,
            "anos": if term == Term::Anos { years } else { None },
        },
    })
}
