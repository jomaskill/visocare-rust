use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidRequest, ValidatesRequest, invalid};

use crate::models::{GuardianRelationship, IdentityDocumentType, Patient, Procedure, User};
use crate::rules::Cpf;
use crate::support::patient_agreements::{self, DocumentAlreadySigned, Guardian};
use crate::support::pdf::PdfRendererUnavailable;
use crate::support::procedure_agreements;
use crate::support::signing_links::Origin;

/// The patient's signature on the procedure's consent term.
#[laravel::input]
pub struct SignedTerm {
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
        let procedure: Procedure = request.model("procedure").await?;
        let patient = Patient::find_or_fail(procedure.patient_id).await?;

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

pub async fn show(Authenticated(user): Authenticated<User>, procedure: Procedure) -> laravel::Result<Page> {
    let patient = owned_patient(&user, &procedure).await?;

    head::merge(Head::new().title("Termo de Consentimento").hidden_from_robots());

    let signed_at = procedure_agreements::current(&procedure)
        .await?
        .and_then(|agreement| agreement.signed_at)
        .map(patient_agreements::signed_on)
        .transpose()?;

    Ok(inertia::render(
        "procedures/Agreement",
        props! {
            procedure => props! {
                id => procedure.id,
                categoryLabel => procedure.category.label(),
            },
            patient => props! {
                id => patient.id,
                name => patient.name.clone(),
            },
            signedAt => signed_at,
            printUrl => format!("/print/procedure/{}", procedure.id),
            preview => procedure_agreements::preview(&procedure, &patient, &user)?,
            signing => patient_agreements::signing_props(&patient, &user)?,
        },
    ))
}

/// Re-signing is deliberate: `replaces_existing` comes from "Assinar nova
/// via", and the new version supersedes the old one, which stays on record.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    procedure: Procedure,
    input: ValidRequest<SignedTerm>,
) -> laravel::Result<Redirect> {
    let mut patient = owned_patient(&user, &procedure).await?;

    laravel::abort_if(procedure_agreements::document_view(procedure.category).is_none(), 404)?;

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

    let request = procedure_agreements::in_clinic_request(
        &procedure,
        &patient,
        &user,
        input.signature_data,
        guardian.as_ref(),
        input.identity_document_type,
        &origin,
    );

    match procedure_agreements::sign(&procedure, request, input.replaces_existing).await {
        Err(error) if error.is::<DocumentAlreadySigned>() => {
            invalid!(signature_data => "Este documento já foi assinado. Gere uma nova via para assinar novamente.")
        }
        Err(error) if error.is::<PdfRendererUnavailable>() => {
            invalid!(signature_data => "Não foi possível gerar o PDF do documento. A assinatura não foi registrada.")
        }
        signed => signed?,
    };

    inertia::flash("toast", "Termo assinado com sucesso!")?;

    Ok(redirect!(show, &procedure))
}

/// The PHP page forbids a procedure whose patient is not the professional's.
async fn owned_patient(user: &User, procedure: &Procedure) -> laravel::Result<Patient> {
    let patient = Patient::find(procedure.patient_id).await?;

    laravel::abort_unless(patient.as_ref().is_some_and(|patient| patient.is_active_for(user)), 403)?;

    patient.ok_or_else(|| laravel::Error::msg("the procedure's patient is missing"))
}
