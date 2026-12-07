use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidRequest, ValidatesRequest, invalid};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::http::handlers::patients;
use crate::models::{
    GuardianRelationship, IdentityDocumentType, Patient, PatientAgreement, PatientAgreementType, User,
};
use crate::rules::Cpf;
use crate::support::patient_agreements::{self, AgreementSignature, DocumentAlreadySigned, Guardian};
use crate::support::pdf::PdfRendererUnavailable;
use crate::support::signing_links::Origin;

const KIND: PatientAgreementType = PatientAgreementType::Anamnese;

/// Question 11, in the order the form lists and the document prints them.
pub(crate) const DISEASES: [&str; 10] = [
    "Febre Reumática",
    "Diabetes",
    "Inchaço e dor nas articulações",
    "Úlcera de estômago ou duodeno",
    "Hepatite",
    "Gastrite crônica",
    "Artrite",
    "Problema de pressão",
    "Dieta ou jejum frequente",
    "Outros",
];

/// The answers so far, sent with a partial reload to preview the document
/// before it is signed.
#[laravel::query]
pub struct Draft {
    pub queixa_principal: Option<String>,
    pub em_tratamento_medico: Option<bool>,
    pub bom_estado_saude: Option<bool>,
    pub usa_medicamento: Option<bool>,
    pub qual_medicamento: Option<String>,
    pub tomou_anestesico: Option<bool>,
    pub reacao_anestesico: Option<bool>,
    pub tem_alergia: Option<bool>,
    pub qual_alergia: Option<String>,
    pub remedio_temperatura_crianca: Option<bool>,
    pub qual_remedio: Option<String>,
    pub sangra_muito: Option<bool>,
    pub dor_no_peito: Option<bool>,
    pub fez_cirurgia: Option<bool>,
    pub usa_marcapasso: Option<bool>,
    pub sinusite: Option<bool>,
    #[default]
    pub doencas: Vec<String>,
    pub doenca_familia: Option<String>,
    pub dor_cabeca_mandibula: Option<bool>,
    pub dificuldade_abrir_boca: Option<bool>,
    pub gravida_amamentando: Option<bool>,
    pub info_adicional_saude: Option<String>,
    pub equipamento_especial: Option<String>,
    pub exames_complementares: Option<bool>,
}

/// The signed questionnaire. The yes/no questions the form marks as
/// mandatory must be answered; the follow-ups and free text may stay blank.
#[laravel::input]
pub struct SignedAnamnese {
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

impl ValidatesRequest for SignedAnamnese {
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

/// The questionnaire starts from the answers on record, so a new via only
/// needs what changed.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    Query(draft): Query<Draft>,
) -> laravel::Result<Page> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    head::merge(Head::new().title(KIND.label()).hidden_from_robots());

    let current = PatientAgreement::current(&patient, KIND).await?;

    let signed_at = current
        .as_ref()
        .and_then(|agreement| agreement.signed_at)
        .map(patient_agreements::signed_on)
        .transpose()?;

    let answers = answers_on_record(current.as_ref().and_then(|agreement| agreement.form_data.as_ref()));
    let preview = patient_agreements::preview(KIND, &patient, &user, &Answers::from(draft).form_data())?;

    Ok(inertia::render(
        "patients/agreements/Anamnese",
        props! {
            patient => props! {
                id => patient.id,
                name => patient.name.clone(),
            },
            signedAt => signed_at,
            printUrl => format!("/print/{}/{}", KIND.print_type(), patient.id),
            answers,
            diseases => DISEASES,
            preview,
            signing => patient_agreements::signing_props(&patient, &user)?,
        },
    ))
}

/// Re-signing is deliberate: `replaces_existing` comes from "Assinar nova
/// via", and the new version supersedes the old one, which stays on record.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut patient: Patient,
    input: ValidRequest<SignedAnamnese>,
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

    let form_data = Answers::from(&input).form_data();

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

    inertia::flash("toast", "Anamnese assinada com sucesso!")?;

    Ok(redirect!(patients::show, &patient))
}

/// The questionnaire in the shape the Livewire form stored it: every key
/// present, blank text as `""`, an unanswered question as `null`, and every
/// disease named.
#[derive(Default, Serialize)]
pub(crate) struct Answers {
    queixa_principal: String,
    em_tratamento_medico: Option<bool>,
    bom_estado_saude: Option<bool>,
    usa_medicamento: Option<bool>,
    qual_medicamento: String,
    tomou_anestesico: Option<bool>,
    reacao_anestesico: Option<bool>,
    tem_alergia: Option<bool>,
    qual_alergia: String,
    remedio_temperatura_crianca: Option<bool>,
    qual_remedio: String,
    sangra_muito: Option<bool>,
    dor_no_peito: Option<bool>,
    fez_cirurgia: Option<bool>,
    usa_marcapasso: Option<bool>,
    sinusite: Option<bool>,
    doencas: Map<String, Value>,
    doenca_familia: String,
    dor_cabeca_mandibula: Option<bool>,
    dificuldade_abrir_boca: Option<bool>,
    gravida_amamentando: Option<bool>,
    info_adicional_saude: String,
    equipamento_especial: String,
    exames_complementares: Option<bool>,
}

impl Answers {
    pub(crate) fn form_data(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

impl From<Draft> for Answers {
    fn from(draft: Draft) -> Self {
        Self {
            queixa_principal: draft.queixa_principal.unwrap_or_default(),
            em_tratamento_medico: draft.em_tratamento_medico,
            bom_estado_saude: draft.bom_estado_saude,
            usa_medicamento: draft.usa_medicamento,
            qual_medicamento: draft.qual_medicamento.unwrap_or_default(),
            tomou_anestesico: draft.tomou_anestesico,
            reacao_anestesico: draft.reacao_anestesico,
            tem_alergia: draft.tem_alergia,
            qual_alergia: draft.qual_alergia.unwrap_or_default(),
            remedio_temperatura_crianca: draft.remedio_temperatura_crianca,
            qual_remedio: draft.qual_remedio.unwrap_or_default(),
            sangra_muito: draft.sangra_muito,
            dor_no_peito: draft.dor_no_peito,
            fez_cirurgia: draft.fez_cirurgia,
            usa_marcapasso: draft.usa_marcapasso,
            sinusite: draft.sinusite,
            doencas: diseases(&draft.doencas),
            doenca_familia: draft.doenca_familia.unwrap_or_default(),
            dor_cabeca_mandibula: draft.dor_cabeca_mandibula,
            dificuldade_abrir_boca: draft.dificuldade_abrir_boca,
            gravida_amamentando: draft.gravida_amamentando,
            info_adicional_saude: draft.info_adicional_saude.unwrap_or_default(),
            equipamento_especial: draft.equipamento_especial.unwrap_or_default(),
            exames_complementares: draft.exames_complementares,
        }
    }
}

impl From<&SignedAnamnese> for Answers {
    fn from(input: &SignedAnamnese) -> Self {
        Self {
            queixa_principal: input.queixa_principal.clone().unwrap_or_default(),
            em_tratamento_medico: input.em_tratamento_medico,
            bom_estado_saude: input.bom_estado_saude,
            usa_medicamento: input.usa_medicamento,
            qual_medicamento: input.qual_medicamento.clone().unwrap_or_default(),
            tomou_anestesico: input.tomou_anestesico,
            reacao_anestesico: input.reacao_anestesico,
            tem_alergia: input.tem_alergia,
            qual_alergia: input.qual_alergia.clone().unwrap_or_default(),
            remedio_temperatura_crianca: input.remedio_temperatura_crianca,
            qual_remedio: input.qual_remedio.clone().unwrap_or_default(),
            sangra_muito: input.sangra_muito,
            dor_no_peito: input.dor_no_peito,
            fez_cirurgia: input.fez_cirurgia,
            usa_marcapasso: input.usa_marcapasso,
            sinusite: input.sinusite,
            doencas: diseases(&input.doencas),
            doenca_familia: input.doenca_familia.clone().unwrap_or_default(),
            dor_cabeca_mandibula: input.dor_cabeca_mandibula,
            dificuldade_abrir_boca: input.dificuldade_abrir_boca,
            gravida_amamentando: input.gravida_amamentando,
            info_adicional_saude: input.info_adicional_saude.clone().unwrap_or_default(),
            equipamento_especial: input.equipamento_especial.clone().unwrap_or_default(),
            exames_complementares: input.exames_complementares,
        }
    }
}

/// Every disease of question 11, ticked or not. Names the form does not list
/// are dropped.
fn diseases(chosen: &[String]) -> Map<String, Value> {
    DISEASES
        .iter()
        .map(|name| (name.to_string(), json!(chosen.iter().any(|choice| choice == name))))
        .collect()
}

/// The stored answers laid over a blank questionnaire, as the Livewire form
/// filled itself in. Keys the form no longer asks, such as the old visit
/// slots, are left behind.
fn answers_on_record(record: Option<&Value>) -> Value {
    let blank = Answers {
        doencas: diseases(&[]),
        ..Answers::default()
    };
    let mut answers = blank.form_data();

    let (Some(Value::Object(record)), Value::Object(blank)) = (record, &mut answers) else {
        return answers;
    };

    for (key, value) in record {
        match (blank.get_mut(key), value) {
            (Some(Value::Object(diseases)), Value::Object(stored)) => {
                for (name, ticked) in stored {
                    if let Some(entry) = diseases.get_mut(name) {
                        *entry = json!(ticked.as_bool().unwrap_or(false));
                    }
                }
            }
            (Some(Value::String(text)), Value::String(stored)) => *text = stored.clone(),
            (Some(answer @ Value::Null), Value::Bool(_)) => *answer = value.clone(),
            _ => {}
        }
    }

    answers
}
