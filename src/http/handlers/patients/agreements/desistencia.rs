use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidRequest, ValidatesRequest, invalid};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::handlers::patients::agreements;
use crate::models::{
    GuardianRelationship, IdentityDocumentType, Patient, PatientAgreement, PatientAgreementType, User,
};
use crate::rules::Cpf;
use crate::support::patient_agreements::{self, AgreementSignature, DocumentAlreadySigned, Guardian};
use crate::support::pdf::PdfRendererUnavailable;
use crate::support::signing_links::Origin;

pub mod draft;

const KIND: PatientAgreementType = PatientAgreementType::DesistenciaInterrupcao;

/// The patient gives the treatment up and is refunded, or the professional
/// ends it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    Desistencia,
    Interrupcao,
}

/// The term the page previews as it is typed, sent with a partial reload.
#[laravel::query]
pub struct Typed {
    pub tipo: Option<String>,
    pub tratamento: Option<String>,
    pub valor_devolucao: Option<String>,
    pub via_devolucao: Option<String>,
}

/// The term as the clinic fills it in. The refund is kept as typed in the
/// BRL mask, `750,50`, because that is how the term prints it. Only a
/// withdrawal refunds anything, so only it states the amount and how it is
/// paid back.
#[laravel::input]
#[validate(authenticated)]
pub struct Term {
    #[validate(
        required.message("Escolha o tipo de documento."),
        invalid = "Escolha o tipo de documento."
    )]
    pub tipo: Tipo,
    #[validate(required.message("Informe o tratamento."), max_length(500).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub tratamento: String,
    #[validate(
        required_if(tipo, "desistencia").message("Informe o valor a devolver."),
        max_length(100).message("O campo :attribute não deve conter mais de :max caracteres.")
    )]
    pub valor_devolucao: Option<String>,
    #[validate(
        required_if(tipo, "desistencia").message("Informe a via de devolução."),
        max_length(200).message("O campo :attribute não deve conter mais de :max caracteres.")
    )]
    pub via_devolucao: Option<String>,
}

impl Term {
    pub fn form_data(&self) -> Value {
        form_data(
            self.tipo,
            &self.tratamento,
            self.valor_devolucao.as_deref(),
            self.via_devolucao.as_deref(),
        )
    }
}

/// The term signed at the clinic: what it says, and the signature.
#[laravel::input]
pub struct SignedTerm {
    #[validate(
        required.message("Escolha o tipo de documento."),
        invalid = "Escolha o tipo de documento."
    )]
    pub tipo: Tipo,
    #[validate(required.message("Informe o tratamento."), max_length(500).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub tratamento: String,
    #[validate(
        required_if(tipo, "desistencia").message("Informe o valor a devolver."),
        max_length(100).message("O campo :attribute não deve conter mais de :max caracteres.")
    )]
    pub valor_devolucao: Option<String>,
    #[validate(
        required_if(tipo, "desistencia").message("Informe a via de devolução."),
        max_length(200).message("O campo :attribute não deve conter mais de :max caracteres.")
    )]
    pub via_devolucao: Option<String>,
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

impl ValidatesRequest for SignedTerm {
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
    Query(typed): Query<Typed>,
) -> laravel::Result<Page> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    head::merge(Head::new().title(KIND.label()).hidden_from_robots());

    let signed_at = PatientAgreement::current(&patient, KIND)
        .await?
        .and_then(|agreement| agreement.signed_at)
        .map(patient_agreements::signed_on)
        .transpose()?;

    let draft = patient_agreements::prepared_draft_props(&patient, KIND).await?;

    let fields = [
        &typed.tipo,
        &typed.tratamento,
        &typed.valor_devolucao,
        &typed.via_devolucao,
    ];
    let preview_data = match (fields.iter().any(|field| field.is_some()), &draft) {
        (true, _) => json!({
            "tipo": typed.tipo.unwrap_or_default(),
            "tratamento": typed.tratamento.unwrap_or_default(),
            "valor_devolucao": typed.valor_devolucao.unwrap_or_default(),
            "via_devolucao": typed.via_devolucao.unwrap_or_default(),
        }),
        (false, Some(draft)) => draft.form_data.clone().unwrap_or(Value::Null),
        (false, None) => Value::Null,
    };
    let preview = patient_agreements::preview(KIND, &patient, &user, &preview_data)?;

    Ok(inertia::render(
        "patients/agreements/Desistencia",
        props! {
            patient => props! {
                id => patient.id,
                name => patient.name.clone(),
                phone => patient.phone.clone(),
            },
            signedAt => signed_at,
            printUrl => format!("/print/{}/{}", KIND.print_type(), patient.id),
            draft,
            preview,
            signing => patient_agreements::signing_props(&patient, &user)?,
        },
    ))
}

/// Signs the term at the counter. A draft the clinic prepared for a link is
/// filled in rather than duplicated; re-signing a signed term is deliberate,
/// through "Assinar nova via".
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut patient: Patient,
    input: ValidRequest<SignedTerm>,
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
        input.tipo,
        &input.tratamento,
        input.valor_devolucao.as_deref(),
        input.via_devolucao.as_deref(),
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

    Ok(redirect!(agreements::index, &patient))
}

/// The term as it is printed and stored, every key present as the Livewire
/// page stored it.
fn form_data(tipo: Tipo, tratamento: &str, valor_devolucao: Option<&str>, via_devolucao: Option<&str>) -> Value {
    json!({
        "tipo": tipo,
        "tratamento": tratamento,
        "valor_devolucao": valor_devolucao.unwrap_or_default(),
        "via_devolucao": via_devolucao.unwrap_or_default(),
    })
}
