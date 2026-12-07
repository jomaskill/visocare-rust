use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};

use crate::models::{
    Appointment, PatientAgreement, PatientAgreementType, PatientContact, Procedure, TreatmentPlan, User,
};

#[model]
pub struct Patient {
    pub id: i64,
    pub user_id: Option<i64>,
    pub name: String,
    pub slug: Option<String>,
    pub phone: Option<String>,
    pub cpf: Option<String>,
    pub birth_date: Option<civil::Date>,
    pub guardian_name: Option<String>,
    pub guardian_cpf: Option<String>,
    pub guardian_birth_date: Option<civil::Date>,
    pub guardian_relationship: Option<GuardianRelationship>,
    pub cep: Option<String>,
    pub logradouro: Option<String>,
    pub numero: Option<String>,
    pub complemento: Option<String>,
    pub bairro: Option<String>,
    pub cidade: Option<String>,
    pub uf: Option<String>,
    pub notes: Option<String>,
    #[default]
    pub follow_up_status: PatientFollowUpStatus,
    pub follow_up_contact_on: Option<civil::Date>,
    pub last_contacted_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub deleted_at: Option<Timestamp>,
    pub anonymised_at: Option<Timestamp>,
    pub archived_by_user_id: Option<i64>,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[has_many]
    pub appointments: HasMany<Appointment>,
    #[has_many]
    pub contacts: HasMany<PatientContact>,
    #[has_many]
    pub procedures: HasMany<Procedure>,
    #[has_many]
    pub treatment_plans: HasMany<TreatmentPlan>,
}

/// The contract identifies the patient as CONTRATANTE with these;
/// `complemento` is optional on purpose.
const CONTRACT_REQUIRED_FIELDS: [&str; 7] = ["cpf", "cep", "logradouro", "numero", "bairro", "cidade", "uf"];

/// What the public signing link challenges the signer with. Kept apart from
/// the contract fields so adding the birth date never blocks a contract...
const CHALLENGE_FIELDS: [&str; 2] = ["cpf", "birth_date"];

impl Patient {
    /// The professional's patients that are still in daily use. Archived
    /// patients are soft deleted and stay out of every listing.
    pub fn for_user(user: &User) -> Condition {
        Patient::user_id.eq(user.id) & Patient::deleted_at.is_null()
    }

    /// The professional's archived patients, kept while the law requires.
    pub fn archived_for(user: &User) -> Condition {
        Patient::user_id.eq(user.id) & Patient::deleted_at.is_not_null()
    }

    /// Name, phone or CPF containing the term.
    pub fn matching(term: &str) -> Condition {
        Patient::name_like(term) | Patient::phone.contains(term) | Patient::cpf.contains(term)
    }

    pub fn name_like(term: &str) -> Condition {
        Patient::name.contains(term)
    }

    /// Nothing booked with the professional from `today` on, so the patient
    /// still needs a nudge to come back.
    pub fn without_upcoming_appointment(user: &User, today: civil::Date) -> Condition {
        !Patient::appointments.exists_where(Appointment::for_user(user) & Appointment::upcoming(today))
    }

    /// A procedure dated after `day`.
    pub fn treated_after(day: civil::Date) -> Condition {
        Patient::procedures.exists_where(Procedure::procedure_date.gt(day))
    }

    /// Missing a signed anamnese or a signed image authorization in its
    /// current version.
    pub fn with_unsigned_documents() -> Condition {
        let signed = |kind: PatientAgreementType| {
            Patient::id.is_in(
                PatientAgreement::query()
                    .filter(PatientAgreement::kind.eq(kind))
                    .filter(PatientAgreement::superseded_at.is_null())
                    .filter(PatientAgreement::signed_at.is_not_null())
                    .select_column(PatientAgreement::patient_id),
            )
        };

        !signed(PatientAgreementType::Anamnese) | !signed(PatientAgreementType::ImageAuthorization)
    }

    /// A slug unique among the professional's patients, archived ones
    /// included, since an archived patient keeps its slug.
    pub async fn unique_slug(name: &str, user: &User, except: Option<i64>) -> laravel::Result<String> {
        let base = name.ascii().slug();
        let mut slug = base.clone();
        let mut counter = 2;

        loop {
            let mut taken = Patient::query()
                .filter(Patient::user_id.eq(user.id))
                .filter(Patient::slug.eq(&slug));

            if let Some(id) = except {
                taken = taken.filter(Patient::id.ne(id));
            }

            if !taken.exists().await? {
                return Ok(slug);
            }

            slug = format!("{base}-{counter}");
            counter += 1;
        }
    }

    /// Whether the patient is one of the professional's, still in daily use.
    pub fn is_active_for(&self, user: &User) -> bool {
        self.user_id == Some(user.id) && !self.is_archived()
    }

    pub fn is_archived(&self) -> bool {
        self.deleted_at.is_some()
    }

    /// `Rua das Flores, 123, Apto 4 — Centro, São Paulo/SP, CEP 01001-000`.
    pub fn full_address(&self) -> Option<String> {
        let street = join(
            [&self.logradouro, &self.numero, &self.complemento].map(|part| filled(part.as_deref())),
            ", ",
        );

        let city = match (filled(self.cidade.as_deref()), filled(self.uf.as_deref())) {
            (Some(cidade), Some(uf)) => Some(format!("{cidade}/{uf}")),
            (cidade, uf) => cidade.or(uf).map(str::to_string),
        };

        let rest = join(
            [
                filled(self.bairro.as_deref()).map(str::to_string),
                city,
                filled(self.cep.as_deref()).map(|cep| format!("CEP {cep}")),
            ],
            ", ",
        );

        join([street, rest], " — ")
    }

    pub fn missing_contract_fields(&self) -> Vec<&'static str> {
        self.missing(&CONTRACT_REQUIRED_FIELDS)
    }

    pub fn has_contract_data(&self) -> bool {
        self.missing_contract_fields().is_empty()
    }

    pub fn missing_challenge_fields(&self) -> Vec<&'static str> {
        self.missing(&CHALLENGE_FIELDS)
    }

    /// Whether the record holds enough to verify a signer instead of taking
    /// their word for it.
    pub fn can_be_challenged(&self) -> bool {
        self.missing_challenge_fields().is_empty()
    }

    /// Age on a given day, not today: a document signed years ago was signed
    /// by someone that many years younger.
    pub fn age_at(&self, day: civil::Date) -> Option<i16> {
        let birth = self.birth_date?;
        let had_birthday = (day.month(), day.day()) >= (birth.month(), birth.day());

        Some(day.year() - birth.year() - i16::from(!had_birthday))
    }

    /// Whether the patient lacked capacity to bind themselves on that day
    /// (Código Civil art. 5º). An unknown birth date is not taken as minority.
    pub fn is_minor_at(&self, day: civil::Date) -> bool {
        self.age_at(day).is_some_and(|age| age < 18)
    }

    pub fn has_guardian_on_file(&self) -> bool {
        filled(self.guardian_name.as_deref()).is_some() && filled(self.guardian_cpf.as_deref()).is_some()
    }

    fn missing(&self, fields: &[&'static str]) -> Vec<&'static str> {
        fields.iter().copied().filter(|field| !self.has_filled(field)).collect()
    }

    fn has_filled(&self, field: &str) -> bool {
        let value = match field {
            "cpf" => &self.cpf,
            "cep" => &self.cep,
            "logradouro" => &self.logradouro,
            "numero" => &self.numero,
            "bairro" => &self.bairro,
            "cidade" => &self.cidade,
            "uf" => &self.uf,
            "birth_date" => return self.birth_date.is_some(),
            _ => return false,
        };

        filled(value.as_deref()).is_some()
    }
}

fn filled(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

fn join<S: AsRef<str>>(parts: impl IntoIterator<Item = Option<S>>, separator: &str) -> Option<String> {
    let parts: Vec<S> = parts.into_iter().flatten().collect();
    let joined = parts.iter().map(AsRef::as_ref).collect::<Vec<_>>().join(separator);

    Some(joined).filter(|joined| !joined.is_empty())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PatientFollowUpStatus {
    #[default]
    AContatar,
    AguardandoResposta,
    SemInteresse,
}

impl PatientFollowUpStatus {
    pub const ALL: [Self; 3] = [Self::AContatar, Self::AguardandoResposta, Self::SemInteresse];

    pub fn value(self) -> &'static str {
        match self {
            Self::AContatar => "a_contatar",
            Self::AguardandoResposta => "aguardando_resposta",
            Self::SemInteresse => "sem_interesse",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AContatar => "A contatar",
            Self::AguardandoResposta => "Aguardando resposta",
            Self::SemInteresse => "Sem interesse",
        }
    }
}

/// How the legal guardian relates to the patient they sign for.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum GuardianRelationship {
    Mae,
    Pai,
    Tutor,
    Curador,
    Outro,
}

impl GuardianRelationship {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mae => "mãe",
            Self::Pai => "pai",
            Self::Tutor => "tutor(a)",
            Self::Curador => "curador(a)",
            Self::Outro => "responsável legal",
        }
    }
}

#[factory(Patient)]
pub struct PatientFactory;

impl PatientFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Patient> {
        let name = fake.name();
        let slug = format!("{}-{}", name.ascii().slug(), fake.unique().number(1..=99_999));

        create!(Patient {
            user: User::factory(),
            name: name,
            slug: slug,
            phone: fake.phone_number(),
        })
    }

    /// Fixed values so tests can assert on the exact formatted address.
    pub fn with_address(self) -> Self {
        self.state(|patient, _| {
            patient
                .cep("01001-000")
                .logradouro("Rua das Flores")
                .numero("123")
                .complemento("Apto 4")
                .bairro("Centro")
                .cidade("São Paulo")
                .uf("SP")
        })
    }

    /// Everything the service contract requires, with a CPF whose check
    /// digits verify.
    pub fn with_contract_data(self) -> Self {
        self.with_address().state(|patient, _| patient.cpf("529.982.247-25"))
    }

    pub fn challengeable(self) -> Self {
        self.with_contract_data()
            .state(|patient, _| patient.birth_date(civil::date(1990, 5, 17)))
    }

    pub fn archived(self) -> Self {
        self.state(|patient, _| patient.deleted_at(laravel::now()))
    }
}
