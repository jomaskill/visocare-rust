use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia;
use laravel::prelude::*;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(
        required.message("Informe sua senha atual."),
        current_password.message("A senha está incorreta."),
    )]
    pub current_password: Password,
    #[validate(
        required.message("Informe a nova senha."),
        password(min = 10, letters, mixed_case, numbers).message(
            "A nova senha deve ter pelo menos 10 caracteres, com letras maiúsculas, minúsculas e números."
        ),
        confirmed.message("A confirmação da senha não coincide."),
    )]
    pub password: Password,
}

pub async fn update(auth: Auth<User>, Valid(input): Valid<UpdatePassword>) -> laravel::Result<Redirect> {
    auth.update_password(&input.password).await?;

    inertia::flash("toast", "Senha atualizada.")?;

    Ok(Redirect::back())
}
