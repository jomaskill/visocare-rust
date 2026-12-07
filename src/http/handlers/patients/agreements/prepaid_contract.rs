use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;
use serde_json::{Value, json};

use crate::models::{Patient, PatientAgreement, PatientAgreementType, User};
use crate::support::patient_agreements;
use crate::support::pdf::PdfRendererUnavailable;
use crate::support::signing_links::{self, Origin, SigningLinkSettings};
use crate::support::{legal_time, money};

pub mod identity;
pub mod signature;

const KIND: PatientAgreementType = PatientAgreementType::ContratoPagamentoAntecipado;

/// The contract's figures as the clinic types them. Amounts are kept as typed
/// in the BRL mask, `1.200,00`, because that is how the contract prints them.
#[laravel::input]
#[validate(authenticated)]
pub struct ContractTerms {
    #[validate(required.message("Informe o procedimento contratado."), max_length(500).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub procedimento: String,
    #[validate(max_length(200).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub areas: Option<String>,
    #[validate(required.message("Informe o número de sessões."), max_length(50).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub num_sessoes: String,
    #[validate(max_length(200).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub insumo: Option<String>,
    #[validate(required.message("Informe o valor total."), max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub valor_total: String,
    #[validate(
        required.message("Informe ao menos uma parcela."),
        min_items(1).message("Informe ao menos uma parcela."),
        max_items(36).message("O cronograma aceita até 36 parcelas.")
    )]
    pub parcelas: Vec<Instalment>,
    #[validate(required.message("Informe o prazo para execução."), max_length(10).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub prazo_execucao: String,
    #[validate(max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub valor_sessao_avulsa: Option<String>,
}

/// One payment of the schedule. Dates and amounts are free: the patient may
/// pay uneven amounts on dates that follow no monthly cadence.
#[laravel::input]
pub struct Instalment {
    #[validate(
        required.message("Informe o vencimento."),
        date.message("Informe uma data válida.")
    )]
    pub vencimento: String,
    #[validate(required.message("Informe o valor."), max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub valor: String,
}

impl ContractTerms {
    /// The figures as they are printed and stored, the schedule in due-date
    /// order however it was typed in.
    pub fn form_data(&self) -> Value {
        let mut parcelas: Vec<&Instalment> = self.parcelas.iter().collect();
        parcelas.sort_by(|a, b| a.vencimento.cmp(&b.vencimento));

        json!({
            "procedimento": self.procedimento,
            "areas": self.areas.clone().unwrap_or_default(),
            "num_sessoes": self.num_sessoes,
            "insumo": self.insumo.clone().unwrap_or_default(),
            "valor_total": self.valor_total,
            "parcelas": parcelas
                .into_iter()
                .map(|parcela| json!({ "vencimento": parcela.vencimento, "valor": parcela.valor }))
                .collect::<Vec<_>>(),
            "prazo_execucao": self.prazo_execucao,
            "valor_sessao_avulsa": self.valor_sessao_avulsa.clone().unwrap_or_default(),
        })
    }

    /// The instalments must add up to the contract price: a mismatch would put
    /// two different totals in the same document. Amounts that cannot be read
    /// as money are left out of the sum, as the Livewire page did.
    fn guard_schedule_total(&self) -> laravel::Result<()> {
        let total = money::cents_from(&self.valor_total).map(i64::from);
        let sum = schedule_sum(self.parcelas.iter().map(|parcela| parcela.valor.as_str()));

        if let (Some(total), Some(sum)) = (total, sum)
            && total != sum
        {
            invalid!(parcelas => format!(
                "A soma das parcelas ({}) não confere com o valor total ({}).",
                brl(sum),
                brl(total),
            ));
        }

        Ok(())
    }
}

/// A new prepaid contract: the figures, then "Gerar contrato".
pub async fn create(Authenticated(user): Authenticated<User>, patient: Patient) -> laravel::Result<Page> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    render(&user, &patient, None).await
}

/// Generates the contract: the filled-in form becomes a real document, with
/// its PDF on file, the professional's signature applied and a signing link,
/// waiting only for the patient's signature.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    input: ValidRequest<ContractTerms>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    let origin = Origin::of(input.request());
    let (terms, _) = input.into_parts();

    let contract = generate(&user, &patient, &terms, None, &origin).await?;

    inertia::flash("toast", "Contrato gerado. Assine aqui ou envie o link para a paciente.")?;

    Ok(Redirect::to(contract_path(&patient, contract.id)))
}

/// The generated contract, waiting for the patient's signature: its live
/// link, the professional's signature on it, the preview and the pad.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    patient_agreement: PatientAgreement,
) -> laravel::Result<Response> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;
    laravel::abort_unless(owns(&patient, &patient_agreement), 404)?;

    if patient_agreement.is_signed() {
        return Ok(redirect!(super::index, &patient).into_response());
    }

    Ok(render(&user, &patient, Some(&patient_agreement)).await?.into_response())
}

/// Editing a generated contract rewrites it, as long as nobody signed it.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    patient_agreement: PatientAgreement,
    input: ValidRequest<ContractTerms>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;
    laravel::abort_unless(owns(&patient, &patient_agreement), 404)?;
    laravel::abort_if(patient_agreement.is_signed(), 403)?;

    let origin = Origin::of(input.request());
    let (terms, _) = input.into_parts();

    let contract = generate(&user, &patient, &terms, Some(patient_agreement.id), &origin).await?;

    inertia::flash("toast", "Contrato gerado. Assine aqui ou envie o link para a paciente.")?;

    Ok(Redirect::to(contract_path(&patient, contract.id)))
}

/// Throws the generated contract away, with its PDF and the professional's
/// pending signature, as long as nobody has signed it.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    patient_agreement: PatientAgreement,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;
    laravel::abort_unless(owns(&patient, &patient_agreement), 404)?;
    laravel::abort_if(
        patient_agreement.is_signed() || patient_agreement.superseded_at.is_some(),
        403,
    )?;

    patient_agreements::discard_counter_signed(patient_agreement).await?;

    inertia::flash("toast", "Contrato excluído.")?;

    Ok(Redirect::to(KIND.form_path(patient.id)))
}

/// The guards every generation passes, then the draft and its link. The
/// professional's own identity and acceptance are checked after the form:
/// they are what make their half of the contract attributable.
async fn generate(
    user: &User,
    patient: &Patient,
    terms: &ContractTerms,
    agreement_id: Option<i64>,
    origin: &Origin,
) -> laravel::Result<PatientAgreement> {
    patient_agreements::guard_contract_data(patient)?;
    terms.guard_schedule_total()?;
    patient_agreements::guard_co_signer(user)?;

    let generated =
        patient_agreements::generate_counter_signed(user, patient, KIND, terms.form_data(), agreement_id, origin).await;

    let contract = match generated {
        Err(error) if error.is::<PdfRendererUnavailable>() => {
            invalid!(contract => "Não foi possível gerar o PDF do contrato. Tente novamente.")
        }
        generated => generated?,
    };

    // A link for a patient the clinic cannot challenge would prove only that
    // somebody held it, so it waits for the CPF and birth date.
    if link_allowed(patient) {
        signing_links::issue_or_reuse(user, patient, KIND.print_type(), contract.id, origin).await?;
    }

    Ok(contract)
}

/// The generated contract as the page shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GeneratedContract {
    id: i64,
    form_data: Option<Value>,
    /// The live issuance's ulid; the URL itself is only handed out on a tap.
    issuance: Option<String>,
    /// When the professional applied their signature to this contract.
    professional_signed_at: Option<String>,
    /// Whether the contract no longer says what the professional signed.
    professional_signature_is_stale: bool,
}

async fn render(user: &User, patient: &Patient, contract: Option<&PatientAgreement>) -> laravel::Result<Page> {
    head::merge(Head::new().title(KIND.label()).hidden_from_robots());

    let (generated, preview) = match contract {
        Some(contract) => {
            let form_data = contract.form_data.clone().unwrap_or(Value::Null);
            let pending = patient_agreements::pending_professional_signature(contract, user).await?;
            let issuance = signing_links::latest_active(patient.id, KIND.print_type(), contract.id)
                .await?
                .map(|issuance| issuance.ulid.to_string());

            let generated = GeneratedContract {
                id: contract.id,
                issuance,
                professional_signed_at: pending
                    .as_ref()
                    .map(|pending| legal_time::legal(pending.applied_at))
                    .transpose()?,
                professional_signature_is_stale: pending
                    .as_ref()
                    .is_some_and(|pending| !pending.matches_form_data(&form_data)),
                form_data: contract.form_data.clone(),
            };

            let preview = patient_agreements::preview_with(
                KIND,
                patient,
                user,
                &form_data,
                json!({ "professional_signature": user.signature_data }),
            )?;

            (Some(generated), Some(preview))
        }
        None => (None, None),
    };

    Ok(inertia::render(
        "patients/agreements/PrepaidContract",
        props! {
            patient => props! {
                id => patient.id,
                name => patient.name.clone(),
                phone => patient.phone.clone(),
            },
            hasContractData => patient.has_contract_data(),
            linkAllowed => link_allowed(patient),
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
            contract => generated,
            preview,
            signing => patient_agreements::signing_props(patient, user)?,
        },
    ))
}

fn link_allowed(patient: &Patient) -> bool {
    patient.can_be_challenged()
        || !laravel::config()
            .section::<SigningLinkSettings>()
            .require_challenge_data
}

fn owns(patient: &Patient, contract: &PatientAgreement) -> bool {
    contract.patient_id == patient.id && contract.kind == KIND
}

fn contract_path(patient: &Patient, id: i64) -> String {
    format!("{}/{id}", KIND.form_path(patient.id))
}

/// The sum of every instalment that reads as money, `None` when none does.
fn schedule_sum<'a>(amounts: impl Iterator<Item = &'a str>) -> Option<i64> {
    amounts
        .filter_map(money::cents_from)
        .map(i64::from)
        .reduce(|sum, amount| sum + amount)
}

fn brl(cents: i64) -> String {
    money::brl(i32::try_from(cents).unwrap_or(i32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_schedule_sums_only_what_reads_as_money() {
        assert_eq!(schedule_sum(["400,00", "800,00"].into_iter()), Some(120_000));
        assert_eq!(schedule_sum(["1.000,00", "", "500,00"].into_iter()), Some(150_000));
        assert_eq!(schedule_sum(["", "abc"].into_iter()), None);
    }
}
