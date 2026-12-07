use laravel::auth::Auth;
use laravel::db::{self, col, values};
use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::http::handlers::dashboard;
use crate::models::Lead;
use crate::models::{Invitation, LeadStatus, ProfessionalCouncil, ServiceCatalogItem, User};
use crate::notifications::NewRegistration;
use crate::rules::{Cpf, ProfessionalRegistration};
use crate::support::signatures::{self, professional_terms};

/// The Spatie role every professional who registers through an invite holds.
const BETA_ROLE: &str = "beta";

#[laravel::input]
#[validate(anyone)]
pub struct RegisterInvited {
    #[validate(required.message("Informe seu nome."), max_length(255).message("O campo nome não deve conter mais de :max caracteres."))]
    pub name: String,
    #[validate(required.message("Informe seu título."), max_length(20).message("O campo título não deve conter mais de :max caracteres."))]
    pub title: String,
    #[validate(
        required.message("Informe seu e-mail."),
        email.message("Informe um e-mail válido, no formato nome@exemplo.com."),
        max_length(255).message("O campo e-mail não deve conter mais de :max caracteres."),
        unique(User::email).message("Este e-mail já está cadastrado."),
    )]
    pub email: String,
    #[validate(
        required.message("Selecione o conselho profissional."),
        invalid = "Selecione o conselho profissional.",
    )]
    pub council: Option<ProfessionalCouncil>,
    #[validate(
        required.message("Informe seu registro profissional."),
        max_length(50).message("O campo registro profissional não deve conter mais de :max caracteres."),
        ProfessionalRegistration,
    )]
    pub council_registration: String,
    #[validate(required.message("Informe seu CPF."), max_length(14).message("O campo CPF não deve conter mais de :max caracteres."), Cpf)]
    pub cpf: String,
    #[validate(accepted.message("É necessário aceitar o termo de assinatura eletrônica."))]
    pub accepted_electronic_terms: bool,
    #[validate(
        required.message("Informe uma senha."),
        password.message("A senha deve ter pelo menos 10 caracteres, com letras maiúsculas, minúsculas e números."),
        confirmed.message("As senhas não coincidem."),
    )]
    pub password: Password,
}

/// What the signed link carries besides its signature. Both are covered by
/// the signature, so they can be trusted once `ValidateSignature` passed.
#[laravel::query]
pub struct InviteLink {
    expires: Option<i64>,
    invitation: Option<String>,
}

pub async fn create(request: Request) -> laravel::Result<Page> {
    head::merge(Head::new().title("Criar Conta").hidden_from_robots());

    let councils: Vec<_> = ProfessionalCouncil::ALL
        .iter()
        .map(|council| {
            json!({
                "value": council.value(),
                "acronym": council.acronym(),
                "label": council.label(),
                "registrationExample": format!("{} {}", council.acronym(), council.registration_example()),
            })
        })
        .collect();

    let action = match request.uri().query() {
        Some(query) => format!("{}?{query}", request.path()),
        None => request.path().to_owned(),
    };

    Ok(inertia::render(
        "auth/InviteRegister",
        props! {
            action,
            councils,
            electronicTermsText => professional_terms::CURRENT_TEXT,
        },
    ))
}

/// Registration is open only while the signed link is: `ValidateSignature`
/// refuses an expired one, and a link signed without an expiry never opens it.
pub async fn store(
    auth: Auth<User>,
    Query(link): Query<InviteLink>,
    input: ValidRequest<RegisterInvited>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(link.expires.is_some(), 403)?;

    let ip_address = input.request().ip().to_string();
    let user_agent = input
        .request()
        .header("user-agent")
        .map(|agent| agent.chars().take(512).collect::<String>());
    let (form, _) = input.into_parts();

    let invitation_id = link.invitation.as_deref().and_then(invitation_id);

    let user = db::transaction_with_attempts(3, async |_| {
        let user = create!(User {
            name: &form.name,
            slug: unique_slug(&form.name).await?,
            email: &form.email,
            email_verified_at: laravel::now(),
            password: &form.password,
            title: &form.title,
            council: form.council,
            council_registration: &form.council_registration,
            cpf: &form.cpf,
            electronic_terms_accepted_at: laravel::now(),
            electronic_terms_version: professional_terms::CURRENT_VERSION,
            electronic_terms_hash: signatures::hash(professional_terms::CURRENT_TEXT),
            electronic_terms_ip: &ip_address,
            electronic_terms_user_agent: user_agent.clone(),
            beta_tester_at: laravel::now(),
        })
        .await?;

        assign_role(&user, BETA_ROLE).await?;

        // A lead that cannot be linked must never cost the professional their
        // account, but a deadlock has to reach the retry above...
        if let Err(error) = db::transaction(async |_| link_lead(&user, invitation_id).await).await {
            if is_deadlock(&error) {
                return Err(error);
            }

            laravel::report(error);
        }

        Ok(user)
    })
    .await?;

    ServiceCatalogItem::seed_defaults_for(&user).await?;

    NewRegistration::announce(&user).await;

    auth.login(&user).await?;

    Ok(redirect!(dashboard::show))
}

/// The id a link carries under [`Invitation::QUERY_KEY`], when it is a
/// positive whole number.
fn invitation_id(value: &str) -> Option<i64> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    value.parse().ok().filter(|id| *id > 0)
}

/// The PHP app's `User::generateSlug`: the name's slug, with four random
/// characters appended when another professional already has it.
async fn unique_slug(name: &str) -> laravel::Result<String> {
    let base = name.ascii().slug();

    if User::query().filter(User::slug.eq(&base)).exists().await? {
        return Ok(format!("{base}-{}", laravel::str::random(4)));
    }

    Ok(base)
}

/// Spatie's `assignRole`, creating the role when a fresh database lacks it.
async fn assign_role(user: &User, name: &str) -> laravel::Result<()> {
    let existing: Option<i64> = db::table("roles")
        .filter(col("name").eq(name))
        .filter(col("guard_name").eq("web"))
        .value("id")
        .await?;

    let role_id =
        match existing {
            Some(id) => id,
            None => db::table("roles")
                .insert_get_id(
                    values! { name: name, guard_name: "web", created_at: laravel::now(), updated_at: laravel::now() },
                    "id",
                )
                .await?,
        };

    db::table("model_has_roles")
        .insert(values! { role_id: role_id, model_type: User::MORPH_TYPE, model_id: user.id })
        .await?;

    Ok(())
}

/// Marks the lead behind the invite as registered by this professional,
/// unless another account already claimed it.
async fn link_lead(user: &User, invitation_id: Option<i64>) -> laravel::Result<()> {
    let Some(lead_id) = invited_lead(user, invitation_id).await? else {
        return Ok(());
    };

    update!(Lead::query().filter(Lead::id.eq(lead_id)).filter(Lead::user_id.is_null()) {
        user_id: user.id,
        registered_at: laravel::now(),
        status: LeadStatus::Registered,
    })
    .await?;

    Ok(())
}

/// The signed invitation's lead wins. Links minted before invitations were
/// recorded fall back to the latest invitation sent to the typed e-mail, then
/// to the one invited lead with that e-mail, when it is unambiguous.
async fn invited_lead(user: &User, invitation_id: Option<i64>) -> laravel::Result<Option<i64>> {
    if let Some(invitation_id) = invitation_id {
        let lead_id: Option<i64> = Invitation::query()
            .filter(Invitation::id.eq(invitation_id))
            .value(Invitation::lead_id)
            .await?
            .flatten();

        if let Some(lead_id) = lead_id {
            let exists = Lead::query().filter(Lead::id.eq(lead_id)).exists().await?;

            return Ok(exists.then_some(lead_id));
        }
    }

    let email = user.email.to_lowercase();

    let invited: Option<i64> = db::table("invitations")
        .filter(db::raw!("lower(recipient_email) = {email}"))
        .filter(col("lead_id").is_not_null())
        .order_by(col("sent_at").desc())
        .order_by(col("id").desc())
        .value("lead_id")
        .await?;

    if invited.is_some() {
        return Ok(invited);
    }

    let candidates: Vec<i64> = Lead::query()
        .filter(Lead::status.eq(LeadStatus::Invited))
        .filter(Lead::user_id.is_null())
        .filter(db::raw!("lower(email) = {email}"))
        .limit(2)
        .pluck(Lead::id)
        .await?;

    Ok(match candidates.as_slice() {
        [lead_id] => Some(*lead_id),
        _ => None,
    })
}

fn is_deadlock(error: &laravel::Error) -> bool {
    error
        .downcast_ref::<db::sqlx::Error>()
        .and_then(db::sqlx::Error::as_database_error)
        .and_then(|error| error.code())
        .is_some_and(|code| matches!(code.as_ref(), "40001" | "40P01"))
}

#[cfg(test)]
mod tests {
    use super::invitation_id;

    #[test]
    fn only_positive_whole_numbers_name_an_invitation() {
        assert_eq!(invitation_id("7"), Some(7));
        assert_eq!(invitation_id("abc"), None);
        assert_eq!(invitation_id("0"), None);
        assert_eq!(invitation_id("-3"), None);
        assert_eq!(invitation_id("+3"), None);
        assert_eq!(invitation_id(""), None);
    }
}
