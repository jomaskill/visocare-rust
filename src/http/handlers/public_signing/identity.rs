use laravel::prelude::*;
use laravel::time::civil;
use laravel::validation::{InvalidInput, ValidRequest, invalid};

use crate::rules::Cpf;
use crate::support::signing_page::{self, Challenge, ChallengeResult, Declaration, Progress, Step};

/// One message for every mismatch: naming the field that failed would turn
/// the step into an oracle for a patient whose id the link already names.
const MISMATCH: &str = "Os dados informados não conferem com o cadastro.";

/// What the signer proves about themselves, and what they state because the
/// clinic does not hold it.
#[laravel::input]
#[validate(anyone)]
pub struct SignerIdentity {
    #[validate(max_length(14).message("O campo :attribute não deve conter mais de :max caracteres."), Cpf)]
    pub challenge_cpf: Option<String>,
    #[validate(date.message("Informe uma data de nascimento válida."))]
    pub challenge_birth_date: Option<civil::Date>,
    #[validate(max_length(14).message("O campo :attribute não deve conter mais de :max caracteres."), Cpf)]
    pub patient_cpf: Option<String>,
    #[validate(
        date.message("Informe uma data de nascimento válida."),
        before_today.message("A data de nascimento deve ser anterior a hoje."),
    )]
    pub patient_birth_date: Option<civil::Date>,
    #[validate(max_length(9).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub cep: Option<String>,
    #[validate(max_length(255).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub logradouro: Option<String>,
    #[validate(max_length(20).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub numero: Option<String>,
    #[validate(max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub complemento: Option<String>,
    #[validate(max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub bairro: Option<String>,
    #[validate(max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub cidade: Option<String>,
    #[validate(min_length(2).message("O campo :attribute deve conter 2 caracteres."), max_length(2).message("O campo :attribute deve conter 2 caracteres."))]
    pub uf: Option<String>,
}

/// Confirms who is signing before anything can be signed. Fields on file are
/// compared, never rewritten: that turns "whoever holds the link" into
/// "whoever also knows what the clinic knows" (Lei 14.063/2020 art. 4º, II,
/// "b"). Fields not on file can only be stated, which is weaker, and the
/// evidence says so.
pub async fn store(
    Params((document_type, model_id)): Params<(String, String)>,
    session: Session,
    input: ValidRequest<SignerIdentity>,
) -> laravel::Result<Redirect> {
    let mut link = super::resume(&document_type, &model_id, input.request()).await?;
    let mut progress = Progress::of(&session, &link.fingerprint);
    super::expect_step(&link, &progress, Step::Identity)?;

    let ip = input.request().ip().to_string();
    let (identity, _) = input.into_parts();
    let patient = &link.patient;
    let challenged = signing_page::challenged_fields(patient);
    let compares_cpf = challenged.contains(&"cpf");
    let compares_birth_date = challenged.contains(&"birth_date");

    missing_answers(&identity, patient, compares_cpf, compares_birth_date)?;

    let result = signing_page::confirm(
        &link.fingerprint,
        &ip,
        Challenge {
            on_file_cpf: patient.cpf.as_deref().filter(|_| compares_cpf),
            declared_cpf: identity.challenge_cpf.as_deref(),
            on_file_birth_date: patient.birth_date.filter(|_| compares_birth_date),
            declared_birth_date: identity.challenge_birth_date,
            clears_limiter: true,
        },
    )
    .await?;

    match result {
        ChallengeResult::Matched => {}
        ChallengeResult::TooManyAttempts { seconds } => {
            invalid!(challenge_cpf => format!("Muitas tentativas. Tente novamente em {seconds} segundos."));
        }
        ChallengeResult::Mismatched => {
            progress.attempts += 1;
            progress.save(&session, &link.fingerprint);

            invalid!(challenge_cpf => MISMATCH);
        }
    }

    signing_page::declare(
        &mut link.patient,
        Declaration {
            cpf: identity.patient_cpf,
            birth_date: identity.patient_birth_date,
            address: [
                ("cep", identity.cep),
                ("logradouro", identity.logradouro),
                ("numero", identity.numero),
                ("bairro", identity.bairro),
                ("cidade", identity.cidade),
                ("uf", identity.uf.map(|uf| uf.to_uppercase())),
            ],
        },
    )
    .await?;

    progress.identity = Some(signing_page::outcome_of(&challenged));
    progress.save(&session, &link.fingerprint);

    Ok(Redirect::back())
}

/// Every field the step needs from this signer: the ones on file to prove,
/// the contract fields the clinic lacks, and the birth date when it is
/// missing.
fn missing_answers(
    identity: &SignerIdentity,
    patient: &crate::models::Patient,
    compares_cpf: bool,
    compares_birth_date: bool,
) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();
    let blank = |value: &Option<String>| value.as_deref().is_none_or(|value| value.trim().is_empty());

    if compares_cpf && blank(&identity.challenge_cpf) {
        errors.add("challenge_cpf", "Informe seu CPF.");
    }

    if compares_birth_date && identity.challenge_birth_date.is_none() {
        errors.add("challenge_birth_date", "Informe sua data de nascimento.");
    }

    if !patient.has_contract_data() {
        let fields = [
            ("patient_cpf", &identity.patient_cpf, "Informe seu CPF."),
            ("cep", &identity.cep, "Informe o CEP."),
            ("logradouro", &identity.logradouro, "Informe o logradouro."),
            ("numero", &identity.numero, "Informe o número."),
            ("bairro", &identity.bairro, "Informe o bairro."),
            ("cidade", &identity.cidade, "Informe a cidade."),
            ("uf", &identity.uf, "Informe a UF."),
        ];

        for (field, value, message) in fields {
            // The CPF on file is challenged, not restated.
            if field == "patient_cpf" && compares_cpf {
                continue;
            }

            if blank(value) {
                errors.add(field, message);
            }
        }
    }

    if !compares_birth_date {
        match identity.patient_birth_date {
            None => {
                errors.add("patient_birth_date", "Informe sua data de nascimento.");
            }
            Some(date) if date <= civil::date(1900, 1, 1) => {
                errors.add("patient_birth_date", "Informe uma data de nascimento válida.");
            }
            Some(_) => {}
        }
    }

    if errors.is_empty() {
        return Ok(());
    }

    Err(errors.into())
}
