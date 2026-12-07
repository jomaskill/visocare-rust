use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidRequest, ValidatesRequest, invalid};
use serde_json::Value;

use super::{KIND, owns};
use crate::http::handlers::patients::agreements;
use crate::models::{GuardianRelationship, IdentityDocumentType, Patient, PatientAgreement, PendingSignature, User};
use crate::rules::Cpf;
use crate::support::patient_agreements::{
    self, AgreementSignature, CoSigner, DocumentAlreadySigned, Guardian, ProfessionalSignatureIsStale,
};
use crate::support::pdf::PdfRendererUnavailable;
use crate::support::signing_links::Origin;

/// The patient's signature taken at the clinic, on the contract as it was
/// generated: the figures come from the stored contract, never the form.
#[laravel::input]
pub struct InClinicSignature {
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
}

impl ValidatesRequest for InClinicSignature {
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

/// Signs the generated contract at the counter. The professional's signature
/// applied when it was generated becomes their own evidence on the same
/// archived bytes; if none still covers these figures, their signing session
/// is evidenced instead.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut patient: Patient,
    patient_agreement: PatientAgreement,
    input: ValidRequest<InClinicSignature>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;
    laravel::abort_unless(owns(&patient, &patient_agreement), 404)?;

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

    patient_agreements::guard_co_signer(&user)?;

    let form_data = patient_agreement.form_data.clone().unwrap_or(Value::Null);
    let pending = patient_agreements::pending_professional_signature(&patient_agreement, &user).await?;
    let co_signer = CoSigner::for_figures(pending.as_ref(), &user, &form_data, &origin);

    let mut request = patient_agreements::in_clinic_request(
        &patient,
        &user,
        KIND,
        input.signature_data,
        guardian.as_ref(),
        input.identity_document_type,
        &origin,
    );
    request.signed_content_sha256 = Some(PendingSignature::hash_form_data(&form_data));

    let signed = patient_agreements::sign_with_co_signer(
        AgreementSignature {
            kind: KIND,
            request,
            form_data: Some(form_data),
            replaces_existing: false,
            target_agreement_id: Some(patient_agreement.id),
        },
        Some(co_signer),
    )
    .await;

    match signed {
        Err(error) if error.is::<DocumentAlreadySigned>() => {
            invalid!(signature_data => "Este contrato já foi assinado.")
        }
        Err(error) if error.is::<ProfessionalSignatureIsStale>() => {
            invalid!(signature_data => "O contrato foi alterado após a sua assinatura. Gere o contrato novamente para assiná-lo como ele está agora.")
        }
        Err(error) if error.is::<PdfRendererUnavailable>() => {
            invalid!(signature_data => "Não foi possível gerar o PDF do documento. A assinatura não foi registrada.")
        }
        signed => signed?,
    };

    inertia::flash("toast", "Contrato assinado com sucesso!")?;

    Ok(redirect!(agreements::index, &patient))
}
