use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use crate::models::{GuardianRelationship, IdentityChallengeOutcome};
use crate::rules::Cpf;
use crate::support::patient_agreements::{self, Guardian};
use crate::support::signing_page::{self, Challenge, ChallengeResult, Progress, StatedGuardian, Step};

/// Who signs for a minor (Código Civil art. 5º).
#[laravel::input]
#[validate(anyone)]
pub struct LegalGuardian {
    #[validate(required.message("Informe o nome do responsável legal."), max_length(255).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub guardian_name: String,
    #[validate(
        required.message("Informe o CPF do responsável legal."),
        max_length(14).message("O campo :attribute não deve conter mais de :max caracteres."),
        Cpf
    )]
    pub guardian_cpf: String,
    #[validate(
        required.message("Informe o vínculo do responsável com o(a) paciente."),
        invalid = "Escolha um vínculo da lista."
    )]
    pub guardian_relationship: GuardianRelationship,
}

/// The guardian states who they are, and is challenged against the cadastro
/// when the clinic already holds their CPF. With nothing on file they are
/// taken at their word, and the evidence says exactly that.
pub async fn store(
    Params((document_type, model_id)): Params<(String, String)>,
    session: Session,
    input: ValidRequest<LegalGuardian>,
) -> laravel::Result<Redirect> {
    let mut link = super::resume(&document_type, &model_id, input.request()).await?;
    let mut progress = Progress::of(&session, &link.fingerprint);
    super::expect_step(&link, &progress, Step::Guardian)?;

    let ip = input.request().ip().to_string();
    let (guardian, _) = input.into_parts();
    let on_file = link.patient.guardian_cpf.clone().filter(|cpf| !cpf.trim().is_empty());

    let result = signing_page::confirm(
        &link.fingerprint,
        &ip,
        Challenge {
            on_file_cpf: on_file.as_deref(),
            declared_cpf: Some(&guardian.guardian_cpf),
            on_file_birth_date: None,
            declared_birth_date: None,
            clears_limiter: false,
        },
    )
    .await?;

    match result {
        ChallengeResult::Matched => {}
        ChallengeResult::TooManyAttempts { seconds } => {
            invalid!(guardian_cpf => format!("Muitas tentativas. Tente novamente em {seconds} segundos."))
        }
        ChallengeResult::Mismatched => {
            progress.attempts += 1;
            progress.save(&session, &link.fingerprint);

            invalid!(guardian_cpf => "Os dados informados não conferem com o cadastro.")
        }
    }

    if on_file.is_none() {
        progress.identity = Some(IdentityChallengeOutcome::Declared);
    }

    let stated = StatedGuardian {
        name: guardian.guardian_name,
        cpf: guardian.guardian_cpf,
        relationship: guardian.guardian_relationship,
    };

    patient_agreements::remember_guardian(&mut link.patient, &Guardian::from(&stated)).await?;

    progress.guardian = Some(stated);
    progress.save(&session, &link.fingerprint);

    Ok(Redirect::back())
}
