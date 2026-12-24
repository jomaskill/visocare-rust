use laravel::prelude::*;
use laravel::time::civil;
use laravel::validation::{ValidRequest, invalid};

use super::{Step, Visit};
use crate::rules::Cpf;
use crate::support::signing_page::{self, Challenge, ChallengeResult};

/// One message for every mismatch, so the check never tells a stranger which
/// of the two they got right.
const MISMATCH: &str = "Os dados informados não conferem com o cadastro.";

#[laravel::input]
#[validate(anyone)]
pub struct VisitorIdentity {
    #[validate(
        required.message("Informe seu CPF."),
        max_length(14).message("O campo :attribute não deve conter mais de :max caracteres."),
        Cpf,
    )]
    pub cpf: String,
    #[validate(
        required.message("Informe sua data de nascimento."),
        invalid = "Informe uma data de nascimento válida."
    )]
    pub birth_date: civil::Date,
}

/// Turns "whoever holds the link" into "whoever also knows what the clinic
/// knows", with the limiter the signing links use.
pub async fn store(
    Params(token): Params<String>,
    session: Session,
    input: ValidRequest<VisitorIdentity>,
) -> laravel::Result<Redirect> {
    let visit = Visit::resolve(&token).await?;
    laravel::abort_unless(visit.step(&session)? != Step::Unavailable, 403)?;

    let ip = input.request().ip().to_string();
    let (identity, _) = input.into_parts();

    let result = signing_page::confirm(
        &format!("result-page:{}", visit.page.id),
        &ip,
        Challenge {
            on_file_cpf: visit.patient.cpf.as_deref(),
            declared_cpf: Some(&identity.cpf),
            on_file_birth_date: visit.patient.birth_date,
            declared_birth_date: Some(identity.birth_date),
            clears_limiter: true,
        },
    )
    .await?;

    match result {
        ChallengeResult::Matched => {}
        ChallengeResult::TooManyAttempts { seconds } => {
            invalid!(cpf => format!("Muitas tentativas. Tente novamente em {seconds} segundos."));
        }
        ChallengeResult::Mismatched => invalid!(cpf => MISMATCH),
    }

    visit.remember_identity(&session);

    Ok(Redirect::to(format!("/meu-resultado/{token}")))
}
