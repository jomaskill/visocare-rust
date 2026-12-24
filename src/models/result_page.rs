use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, civil};

use crate::models::Patient;

/// "Meu Resultado": the private page a patient opens from the link their
/// professional hands them. A patient keeps the same link across procedures
/// until the professional revokes it.
#[model]
pub struct ResultPage {
    pub id: i64,
    pub patient_id: i64,
    pub token: String,
    /// When the patient first got past the identity check.
    pub first_opened_at: Option<Timestamp>,
    pub last_opened_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub patient: BelongsTo<Patient>,
}

impl ResultPage {
    pub fn live() -> Condition {
        ResultPage::revoked_at.is_null()
    }

    /// The patient's working link, if they have one.
    pub async fn live_for(patient: &Patient) -> laravel::Result<Option<Self>> {
        ResultPage::query()
            .filter(ResultPage::patient_id.eq(patient.id))
            .filter(ResultPage::live())
            .first()
            .await
    }

    pub fn url(&self) -> String {
        laravel::url::to(&format!("/meu-resultado/{}", self.token))
    }
}

/// Why a patient can't have a result page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultPageBlocker {
    /// Without a CPF and a birth date on file the page has nothing to check
    /// its visitor against.
    IncompleteIdentity,
    /// The page has no identity check for a guardian.
    Minor,
}

impl ResultPageBlocker {
    pub fn of(patient: &Patient, today: civil::Date) -> Option<Self> {
        if !patient.can_be_challenged() {
            return Some(Self::IncompleteIdentity);
        }

        patient.is_minor_at(today).then_some(Self::Minor)
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::IncompleteIdentity => {
                "Preencha o CPF e a data de nascimento do paciente para criar a página. São eles que protegem o acesso."
            }
            Self::Minor => "A página ainda não está disponível para pacientes menores de idade.",
        }
    }
}

#[factory(ResultPage)]
pub struct ResultPageFactory;

impl ResultPageFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ResultPage> {
        create!(ResultPage {
            patient: Patient::factory().challengeable(),
            token: laravel::str::random(40),
        })
    }

    pub fn revoked(self) -> Self {
        self.state(|page, _| page.revoked_at(laravel::now()))
    }
}
