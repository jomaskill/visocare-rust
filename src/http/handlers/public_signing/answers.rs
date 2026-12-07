use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::patients::agreements::anamnese::{self, Answers};
use crate::http::handlers::patients::agreements::image_authorization::{Identification, Term};
use crate::support::signing_page::{self, Document, Progress, Step};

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

/// The health questionnaire as the patient answers it on their own device.
/// The yes/no questions the form marks as mandatory must be answered; the
/// follow-ups and free text may stay blank.
#[laravel::input]
#[validate(anyone)]
pub struct AnamneseAnswers {
    #[validate(
        required.message("Informe a queixa principal."),
        max_length(500).message("A queixa principal deve ter no máximo 500 caracteres.")
    )]
    pub queixa_principal: Option<String>,
    #[validate(required.message("Responda se está sob tratamento médico."))]
    pub em_tratamento_medico: Option<bool>,
    #[validate(required.message("Responda se está em bom estado de saúde."))]
    pub bom_estado_saude: Option<bool>,
    #[validate(required.message("Responda se faz uso de medicamento."))]
    pub usa_medicamento: Option<bool>,
    pub qual_medicamento: Option<String>,
    #[validate(required.message("Responda se já tomou anestésico."))]
    pub tomou_anestesico: Option<bool>,
    pub reacao_anestesico: Option<bool>,
    #[validate(required.message("Responda se tem algum tipo de alergia."))]
    pub tem_alergia: Option<bool>,
    pub qual_alergia: Option<String>,
    pub remedio_temperatura_crianca: Option<bool>,
    pub qual_remedio: Option<String>,
    #[validate(required.message("Responda se sangra muito ao se cortar ou extrair dente."))]
    pub sangra_muito: Option<bool>,
    #[validate(required.message("Responda se sente dor no peito após esforço."))]
    pub dor_no_peito: Option<bool>,
    #[validate(required.message("Responda se já fez alguma cirurgia."))]
    pub fez_cirurgia: Option<bool>,
    #[validate(required.message("Responda se faz uso de marcapasso ou válvula cardíaca."))]
    pub usa_marcapasso: Option<bool>,
    #[validate(required.message("Responda se já teve ou tem sinusite."))]
    pub sinusite: Option<bool>,
    #[serde(default)]
    pub doencas: Vec<String>,
    pub doenca_familia: Option<String>,
    #[validate(required.message("Responda se sente dor de cabeça, mandíbula, ouvido ou na face."))]
    pub dor_cabeca_mandibula: Option<bool>,
    #[validate(required.message("Responda se tem dificuldade ou barulho ao abrir a boca."))]
    pub dificuldade_abrir_boca: Option<bool>,
    #[validate(required.message("Responda se está grávida ou amamentando."))]
    pub gravida_amamentando: Option<bool>,
    pub info_adicional_saude: Option<String>,
    pub equipamento_especial: Option<String>,
    #[validate(required.message("Responda se há exames complementares."))]
    pub exames_complementares: Option<bool>,
}

/// The signer's answers to the document, checked before the signature step
/// shows the document they produce. Answering again from the signature step
/// replaces them, which is how "Voltar" returns to the questionnaire.
pub async fn store(
    Params((document_type, model_id)): Params<(String, String)>,
    session: Session,
    request: Request,
) -> laravel::Result<Redirect> {
    let link = super::resume(&document_type, &model_id, &request).await?;
    let mut progress = Progress::of(&session, &link.fingerprint);

    laravel::abort_unless(link.document.asks_questions(), 404)?;
    laravel::abort_unless(
        matches!(signing_page::step(&link, &progress)?, Step::Form | Step::Signature),
        403,
    )?;

    progress.answers = Some(match link.document {
        Document::ImageAuthorization => image_authorization(&request.validate().await?),
        Document::Anamnese => anamnese(request.validate().await?),
        Document::Procedure | Document::ServiceContract | Document::WithdrawalTerm | Document::PrepaidContract => {
            return Err(laravel::abort(404));
        }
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

/// The questionnaire in the shape the clinic's own form stores it.
fn anamnese(answers: AnamneseAnswers) -> Value {
    Answers::from(anamnese::Draft {
        queixa_principal: answers.queixa_principal,
        em_tratamento_medico: answers.em_tratamento_medico,
        bom_estado_saude: answers.bom_estado_saude,
        usa_medicamento: answers.usa_medicamento,
        qual_medicamento: answers.qual_medicamento,
        tomou_anestesico: answers.tomou_anestesico,
        reacao_anestesico: answers.reacao_anestesico,
        tem_alergia: answers.tem_alergia,
        qual_alergia: answers.qual_alergia,
        remedio_temperatura_crianca: answers.remedio_temperatura_crianca,
        qual_remedio: answers.qual_remedio,
        sangra_muito: answers.sangra_muito,
        dor_no_peito: answers.dor_no_peito,
        fez_cirurgia: answers.fez_cirurgia,
        usa_marcapasso: answers.usa_marcapasso,
        sinusite: answers.sinusite,
        doencas: answers.doencas,
        doenca_familia: answers.doenca_familia,
        dor_cabeca_mandibula: answers.dor_cabeca_mandibula,
        dificuldade_abrir_boca: answers.dificuldade_abrir_boca,
        gravida_amamentando: answers.gravida_amamentando,
        info_adicional_saude: answers.info_adicional_saude,
        equipamento_especial: answers.equipamento_especial,
        exames_complementares: answers.exames_complementares,
    })
    .form_data()
}
