use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::models::User;
use crate::support::signatures::{self, professional_terms};

#[laravel::input]
#[validate(authenticated)]
pub struct AcceptTerms {
    #[validate(accepted.message("Marque a caixa para aceitar o termo."))]
    pub accepted: bool,
}

/// The clinic's own admission that the electronic means is valid, required of
/// both parties by MP 2.200-2/2001 art. 10, § 2. Recorded once with its
/// version and the hash of the exact wording, so every signature can name the
/// text that was accepted...
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    input: ValidRequest<AcceptTerms>,
) -> laravel::Result<Redirect> {
    let request = input.request();

    let ip_address = request.ip().to_string();
    let user_agent = request
        .header("user-agent")
        .map(|agent| agent.chars().take(512).collect::<String>());

    update!(user {
        electronic_terms_accepted_at: laravel::now(),
        electronic_terms_version: professional_terms::CURRENT_VERSION,
        electronic_terms_hash: signatures::hash(professional_terms::CURRENT_TEXT),
        electronic_terms_ip: ip_address,
        electronic_terms_user_agent: user_agent,
    })
    .await?;

    inertia::flash("toast", "Termo de assinatura eletrônica aceito.")?;

    Ok(Redirect::back())
}
