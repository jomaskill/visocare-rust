use laravel::auth::{Authenticatable, MustVerifyEmail, RememberToken, policy};
use laravel::db::{self, col, values};
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::ServiceCatalogItem;

#[model]
#[derive(Authenticatable, MustVerifyEmail)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub slug: Option<String>,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub title: Option<String>,
    pub council: Option<ProfessionalCouncil>,
    pub council_registration: Option<String>,
    pub cpf: Option<String>,
    pub signature_data: Option<String>,
    pub electronic_terms_accepted_at: Option<Timestamp>,
    pub electronic_terms_version: Option<String>,
    pub electronic_terms_hash: Option<String>,
    pub electronic_terms_ip: Option<String>,
    pub electronic_terms_user_agent: Option<String>,
    pub beta_tester_at: Option<Timestamp>,
    pub disabled_at: Option<Timestamp>,
    pub google_auto_link_blocked_at: Option<Timestamp>,
    pub app_tour_completed_at: Option<Timestamp>,
    #[serde(skip)]
    pub two_factor_secret: Option<String>,
    #[serde(skip)]
    pub two_factor_recovery_codes: Option<String>,
    pub two_factor_confirmed_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many]
    pub catalog_items: HasMany<ServiceCatalogItem>,
}

impl User {
    /// The class name the PHP app stores in polymorphic columns for a user...
    pub const MORPH_TYPE: &str = r"App\Models\User";

    /// The first letter of the first and last name parts, for the avatar.
    pub fn initials(&self) -> String {
        let mut parts = self.name.split_whitespace();

        let first = parts.next().and_then(|part| part.chars().next());
        let last = parts.next_back().and_then(|part| part.chars().next());

        match (first, last) {
            (Some(first), Some(last)) => format!("{first}{last}").to_uppercase(),
            (Some(first), None) => first.to_uppercase().to_string(),
            _ => String::new(),
        }
    }

    /// An acceptance only counts while it names the wording currently on offer.
    pub fn has_accepted_electronic_terms(&self, current_version: &str) -> bool {
        self.electronic_terms_accepted_at.is_some() && self.electronic_terms_version.as_deref() == Some(current_version)
    }

    /// The council and registration as they are printed on signed documents.
    pub fn professional_registration(&self) -> Option<String> {
        let council = self.council?;
        let registration = self.council_registration.as_deref()?;

        council
            .accepts_registration(registration)
            .then(|| council.formatted_registration(registration))
    }

    /// Dentists may not advertise prices (Código de Ética Odontológica, art.
    /// 44), and without a council on file nobody can tell who is one.
    pub fn may_advertise_prices(&self) -> bool {
        self.council.is_some_and(|council| council != ProfessionalCouncil::Cro)
    }

    /// Beta testers keep the beta plan; everyone else gets their highest plan
    /// role, or the free plan when they hold none.
    pub async fn subscription_plan(&self) -> laravel::Result<SubscriptionPlan> {
        if self.beta_tester_at.is_some() {
            return Ok(SubscriptionPlan::Beta);
        }

        let roles: Vec<String> = db::table("model_has_roles")
            .join("roles", col("roles.id").eq(col("model_has_roles.role_id")))
            .filter(col("model_has_roles.model_type").eq(Self::MORPH_TYPE))
            .filter(col("model_has_roles.model_id").eq(self.id))
            .pluck("roles.name")
            .await?;

        Ok(SubscriptionPlan::ALL
            .into_iter()
            .filter(|plan| {
                plan.role_name()
                    .is_some_and(|role| roles.iter().any(|name| name == role))
            })
            .max_by_key(|plan| plan.tier())
            .unwrap_or(SubscriptionPlan::Free))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SubscriptionPlan {
    Free,
    Pro,
    Beta,
}

impl SubscriptionPlan {
    pub const ALL: [Self; 3] = [Self::Free, Self::Pro, Self::Beta];

    pub fn label(self) -> &'static str {
        match self {
            Self::Free => "Gratuito",
            Self::Pro => "Profissional",
            Self::Beta => "Beta",
        }
    }

    /// The Spatie role that grants this plan; beta comes from `beta_tester_at`.
    pub fn role_name(self) -> Option<&'static str> {
        match self {
            Self::Free => Some("plan_free"),
            Self::Pro => Some("plan_pro"),
            Self::Beta => None,
        }
    }

    fn tier(self) -> u8 {
        match self {
            Self::Free => 0,
            Self::Pro => 1,
            Self::Beta => 2,
        }
    }
}

impl User {
    /// The Spatie role that marks a VisoCare operator rather than a professional.
    pub const ADMIN_ROLE: &str = "admin";

    /// Spatie's `hasRole('admin')`, which matches the role by name on any guard.
    pub async fn is_admin(&self) -> laravel::Result<bool> {
        db::table("model_has_roles")
            .join("roles", col("roles.id").eq(col("model_has_roles.role_id")))
            .filter(col("model_has_roles.model_type").eq(Self::MORPH_TYPE))
            .filter(col("model_has_roles.model_id").eq(self.id))
            .filter(col("roles.name").eq(Self::ADMIN_ROLE))
            .exists()
            .await
    }
}

/// The back office for VisoCare operators: the user list, leads and invites.
pub struct AdminPolicy;

#[policy]
impl AdminPolicy {
    pub async fn access(user: &User) -> laravel::Result<bool> {
        user.is_admin().await
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum ProfessionalCouncil {
    Cro,
    Crm,
    Coren,
    Crbm,
}

impl ProfessionalCouncil {
    pub const ALL: [Self; 4] = [Self::Cro, Self::Crm, Self::Coren, Self::Crbm];

    pub fn value(self) -> &'static str {
        match self {
            Self::Cro => "cro",
            Self::Crm => "crm",
            Self::Coren => "coren",
            Self::Crbm => "crbm",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|council| council.value() == value.trim().to_lowercase())
    }

    pub fn acronym(self) -> &'static str {
        match self {
            Self::Cro => "CRO",
            Self::Crm => "CRM",
            Self::Coren => "COREN",
            Self::Crbm => "CRBM",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cro => "Conselho Regional de Odontologia",
            Self::Crm => "Conselho Regional de Medicina",
            Self::Coren => "Conselho Regional de Enfermagem",
            Self::Crbm => "Conselho Regional de Biomedicina",
        }
    }

    pub fn registration_example(self) -> &'static str {
        match self {
            Self::Cro => "MG-069427",
            Self::Crm => "MG-123456",
            Self::Coren => "MG-123456-ENF",
            Self::Crbm => "3-12345",
        }
    }

    /// Accepts any registration shaped like a registry number, rejecting only
    /// one written under a different council's acronym.
    pub fn accepts_registration(self, registration: &str) -> bool {
        let registration = registration.trim();

        if registration.is_empty() || registration.chars().count() > 50 {
            return false;
        }

        let allowed =
            |character: char| character.is_alphabetic() || character.is_numeric() || " ./-".contains(character);

        if !registration.chars().all(allowed) || !registration.chars().any(char::is_numeric) {
            return false;
        }

        match leading_acronym(registration) {
            Some(acronym) => acronym == self.acronym(),
            None => true,
        }
    }

    /// `CRO MG-069427`, whether or not the professional typed the acronym.
    pub fn formatted_registration(self, registration: &str) -> String {
        let registration = registration.trim();

        let number = match leading_acronym(registration) {
            Some(acronym) => registration[acronym.len()..].trim_start_matches([' ', '.', '/', '-']),
            None => registration,
        };

        format!("{} {}", self.acronym(), number.trim())
    }
}

/// The council acronym a registration opens with, when it is followed by a
/// separator, as in `CRO MG-069427` but not `CROMG`...
fn leading_acronym(registration: &str) -> Option<&'static str> {
    let upper = registration.to_uppercase();

    ["COREN", "CRBM", "CRO", "CRM"].into_iter().find(|acronym| {
        upper.starts_with(acronym)
            && upper[acronym.len()..]
                .chars()
                .next()
                .is_some_and(|character| " ./-".contains(character))
    })
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn admin(self) -> Self {
        self.after_creating(|user| async move {
            let role_id: Option<i64> = db::table("roles")
                .filter(col("name").eq(User::ADMIN_ROLE))
                .filter(col("guard_name").eq("web"))
                .value("id")
                .await?;

            let role_id = match role_id {
                Some(id) => id,
                None => {
                    db::table("roles")
                        .insert_get_id(
                            values! {
                                name: User::ADMIN_ROLE,
                                guard_name: "web",
                                created_at: laravel::now(),
                                updated_at: laravel::now(),
                            },
                            "id",
                        )
                        .await?
                }
            };

            db::table("model_has_roles")
                .insert(values! { role_id: role_id, model_type: User::MORPH_TYPE, model_id: user.id })
                .await?;

            Ok(())
        })
    }
}
