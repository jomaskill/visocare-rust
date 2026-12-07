use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct StoreSignature {
    #[validate(
        required.message("Desenhe sua assinatura antes de salvar."),
        starts_with("data:image/").message("O campo :attribute deve começar com um dos seguintes valores: :values."),
    )]
    pub signature_data: String,
}

pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<StoreSignature>,
) -> laravel::Result<Redirect> {
    update!(user {
        signature_data: input.signature_data
    })
    .await?;

    inertia::flash("toast", "Assinatura salva.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(mut user): Authenticated<User>) -> laravel::Result<Redirect> {
    update!(user {
        signature_data: None::<String>
    })
    .await?;

    inertia::flash("toast", "Assinatura removida.")?;

    Ok(Redirect::back())
}
