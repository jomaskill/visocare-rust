use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::http::handlers::patients::agreements::image_authorization::{Identification, Term};
use crate::support::signing_page::{Document, Progress, Step};

/// The image authorization's choices, each made separately (LGPD art. 8º,
/// § 4º). Refusing every use is a valid answer.
#[laravel::input]
#[validate(anyone)]
pub struct ImageAuthorizationChoices {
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
}

/// The signer's answers to the document, checked before the signature step
/// shows the document they produce.
pub async fn store(
    Params((document_type, model_id)): Params<(String, String)>,
    session: Session,
    input: ValidRequest<ImageAuthorizationChoices>,
) -> laravel::Result<Redirect> {
    let link = super::resume(&document_type, &model_id, input.request()).await?;
    let mut progress = Progress::of(&session, &link.fingerprint);
    super::expect_step(&link, &progress, Step::Form)?;

    let (choices, _) = input.into_parts();

    progress.answers = Some(match link.document {
        Document::ImageAuthorization => image_authorization(&choices),
    });
    progress.save(&session, &link.fingerprint);

    Ok(Redirect::back())
}

/// The choices as they are printed and stored.
fn image_authorization(choices: &ImageAuthorizationChoices) -> Value {
    json!({
        "finalidades": {
            "divulgacao": choices.allows_divulgacao,
            "ensino": choices.allows_ensino,
        },
        "identificacao": choices.identification,
        "prazo": {
            "tipo": choices.prazo_tipo,
            "anos": if choices.prazo_tipo == Term::Anos { choices.prazo_anos } else { None },
        },
    })
}
