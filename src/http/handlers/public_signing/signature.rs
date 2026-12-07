use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::signature_documents;
use crate::support::patient_agreements::{
    self, AgreementSignature, CoSigner, DocumentAlreadySigned, ProfessionalSignatureIsStale,
};
use crate::support::pdf::PdfRendererUnavailable;
use crate::support::procedure_agreements;
use crate::support::signatures::evidence::Signable;
use crate::support::signing_links::Origin;
use crate::support::signing_page::{self, Completion, DOWNLOAD_TTL_MINUTES, Progress, Step, Subject};

#[laravel::input]
#[validate(anyone)]
pub struct RemoteSignature {
    #[validate(
        required.message("Assine no campo acima para continuar."),
        starts_with("data:image/").message("Assine no campo acima para continuar.")
    )]
    pub signature_data: String,
    #[validate(accepted.message("É necessário aceitar a assinatura eletrônica para assinar o documento."))]
    pub accepted_electronic_terms: bool,
}

/// Takes the signature. Only a signer who passed every earlier step gets
/// here, a leaked link can never supersede a signed document, and the signer
/// leaves with a short-lived link to the exact PDF that was archived.
pub async fn store(
    Params((document_type, model_id)): Params<(String, String)>,
    session: Session,
    input: ValidRequest<RemoteSignature>,
) -> laravel::Result<Redirect> {
    let mut link = super::resume(&document_type, &model_id, input.request()).await?;
    let progress = Progress::of(&session, &link.fingerprint);

    // The professional's signature went away after the page was opened, so
    // the page now says the contract is not ready, and nothing is signed.
    if signing_page::step(&link, &progress)? == Step::ProfessionalSignatureMissing {
        return Ok(Redirect::back());
    }

    super::expect_step(&link, &progress, Step::Signature)?;

    let origin = Origin::of(input.request());
    let (signature, _) = input.into_parts();

    // The identity step may have filled in the cadastro since the link was
    // resolved, and the evidence snapshots it as it stands now.
    link.patient = crate::models::Patient::find_or_fail(link.patient.id).await?;

    let request = signing_page::public_request(&link, &progress, signature.signature_data, &origin)?;

    // A leaked link can never supersede a signed document...
    let signed = match (&link.subject, link.document.kind()) {
        (Subject::Procedure(procedure), _) => procedure_agreements::sign(procedure, request, false)
            .await
            .map(|agreement| Signable::from(&agreement)),
        // The professional signed when the contract was generated, from their
        // own device and at their own moment: that evidence is read from the
        // signature they applied, never reconstructed from this request.
        (subject, Some(kind)) => patient_agreements::sign_with_co_signer(
            AgreementSignature {
                kind,
                request,
                form_data: link.form_data(progress.answers.as_ref()),
                replaces_existing: false,
                target_agreement_id: match subject {
                    Subject::Draft(draft) => Some(draft.id),
                    _ => None,
                },
            },
            link.professional_signature.as_ref().map(CoSigner::from_pending),
        )
        .await
        .map(|agreement| Signable::from(&agreement)),
        (_, None) => return Err(laravel::abort(404)),
    };

    let signed = match signed {
        Err(error) if error.is::<DocumentAlreadySigned>() => return Err(laravel::abort(403)),
        Err(error) if error.is::<ProfessionalSignatureIsStale>() => {
            invalid!(signature_data => "O contrato foi alterado depois que o profissional o assinou. Peça à clínica que gere o contrato novamente e envie um novo link.")
        }
        Err(error) if error.is::<PdfRendererUnavailable>() => {
            invalid!(signature_data => "Não foi possível gerar o PDF do documento. A assinatura não foi registrada.")
        }
        signed => signed?,
    };

    let event = signing_page::consume(&link, signed).await?;

    Completion {
        fingerprint: link.fingerprint.clone(),
        download_url: laravel::url::temporary_signed_route(
            signature_documents::show,
            DOWNLOAD_TTL_MINUTES.minutes(),
            event.ulid.to_string(),
        )?,
    }
    .flash(&session);
    Progress::forget(&session, &link.fingerprint);

    Ok(Redirect::back())
}
