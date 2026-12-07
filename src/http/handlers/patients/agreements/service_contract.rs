use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidRequest, ValidatesRequest, invalid};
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
pub mod identity;

const KIND: PatientAgreementType = PatientAgreementType::ContratoPrestacaoServicos;

/// The figures the page previews as they are typed, sent with a partial
/// reload.
#[laravel::query]
pub struct Figures {
    pub procedimentos: Option<String>,
    pub num_sessoes: Option<String>,
    pub valor_total: Option<String>,
    pub forma_pagamento: Option<String>,
}

/// The contract as the clinic fills it in. The total is kept as typed in the
/// BRL mask, `1.200,00`, because that is how the contract prints it.
#[laravel::input]
#[validate(authenticated)]
pub struct ContractFigures {
    #[validate(required.message("Informe os procedimentos contratados."), max_length(500).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub procedimentos: String,
    #[validate(required.message("Informe o número de sessões."), max_length(50).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub num_sessoes: String,
    #[validate(required.message("Informe o valor total."), max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub valor_total: String,
    #[validate(required.message("Informe a forma de pagamento."), max_length(200).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub forma_pagamento: String,
}

impl ContractFigures {
    pub fn form_data(&self) -> Value {
        form_data(
            &self.procedimentos,
            &self.num_sessoes,
            &self.valor_total,
            &self.forma_pagamento,
        )
    }
}

/// The contract signed at the clinic: its figures and the signature.
#[laravel::input]
pub struct SignedContract {
    #[validate(required.message("Informe os procedimentos contratados."), max_length(500).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub procedimentos: String,
    #[validate(required.message("Informe o número de sessões."), max_length(50).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub num_sessoes: String,
    #[validate(required.message("Informe o valor total."), max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub valor_total: String,
    #[validate(required.message("Informe a forma de pagamento."), max_length(200).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub forma_pagamento: String,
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

impl ValidatesRequest for SignedContract {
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
    Query(figures): Query<Figures>,
) -> laravel::Result<Page> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    head::merge(Head::new().title(KIND.label()).hidden_from_robots());

    let signed_at = PatientAgreement::current(&patient, KIND)
        .await?
        .and_then(|agreement| agreement.signed_at)
        .map(patient_agreements::signed_on)
        .transpose()?;

    let draft = patient_agreements::prepared_draft_props(&patient, KIND).await?;

    let typed = [
        &figures.procedimentos,
        &figures.num_sessoes,
        &figures.valor_total,
        &figures.forma_pagamento,
    ];
    let preview_data = match (typed.iter().any(|figure| figure.is_some()), &draft) {
        (true, _) => form_data(
            figures.procedimentos.as_deref().unwrap_or_default(),
            figures.num_sessoes.as_deref().unwrap_or_default(),
            figures.valor_total.as_deref().unwrap_or_default(),
            figures.forma_pagamento.as_deref().unwrap_or_default(),
        ),
        (false, Some(draft)) => draft.form_data.clone().unwrap_or(Value::Null),
        (false, None) => Value::Null,
    };
    let preview = patient_agreements::preview(KIND, &patient, &user, &preview_data)?;

    Ok(inertia::render(
        "patients/agreements/ServiceContract",
        props! {
            patient => props! {
                id => patient.id,
                name => patient.name.clone(),
                phone => patient.phone.clone(),
            },
            signedAt => signed_at,
            printUrl => format!("/print/{}/{}", KIND.print_type(), patient.id),
            hasContractData => patient.has_contract_data(),
            identity => props! {
                cpf => patient.cpf.clone().unwrap_or_default(),
                birth_date => patient.birth_date.map(|born| born.to_string()).unwrap_or_default(),
                cep => patient.cep.clone().unwrap_or_default(),
                logradouro => patient.logradouro.clone().unwrap_or_default(),
                numero => patient.numero.clone().unwrap_or_default(),
                complemento => patient.complemento.clone().unwrap_or_default(),
                bairro => patient.bairro.clone().unwrap_or_default(),
                cidade => patient.cidade.clone().unwrap_or_default(),
                uf => patient.uf.clone().unwrap_or_default(),
            },
            draft,
            preview,
            signing => patient_agreements::signing_props(&patient, &user)?,
        },
    ))
}

/// Signs the contract at the counter. A draft the clinic prepared for a link
/// is filled in rather than duplicated; re-signing a signed contract is
/// deliberate, through "Assinar nova via".
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut patient: Patient,
    input: ValidRequest<SignedContract>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    let origin = Origin::of(input.request());
    let (input, _) = input.into_parts();

    patient_agreements::guard_contract_data(&patient)?;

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
        &input.procedimentos,
        &input.num_sessoes,
        &input.valor_total,
        &input.forma_pagamento,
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

    inertia::flash("toast", "Contrato assinado com sucesso!")?;

    Ok(redirect!(agreements::index, &patient))
}

/// The figures as they are printed and stored.
fn form_data(procedimentos: &str, num_sessoes: &str, valor_total: &str, forma_pagamento: &str) -> Value {
    json!({
        "procedimentos": procedimentos,
        "num_sessoes": num_sessoes,
        "valor_total": valor_total,
        "forma_pagamento": forma_pagamento,
    })
}
