use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::User;
use crate::support::retention;

#[laravel::input]
#[validate(authenticated)]
pub struct DeleteAccount {
    #[validate(
        required.message("É obrigatória a indicação de um valor para o campo senha."),
        current_password.message("A senha está incorreta."),
    )]
    pub password: Password,
}

/// Deleting the user detaches every patient from their owner, which would
/// leave signed prontuários and contracts with nobody responsible for them —
/// what Lei 13.787/2018 art. 6º and LGPD art. 16, I forbid. So the account
/// stays while any patient's records are inside their retention period.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    auth: Auth<User>,
    inertia: Inertia,
    Valid(_): Valid<DeleteAccount>,
) -> laravel::Result<Redirect> {
    let retained = retention::retained_patient_count(&user).await?;

    if retained > 0 {
        invalid!(password => format!(
            "Você é responsável pela guarda dos documentos assinados de {retained} paciente(s). \
             Desative a conta em vez de excluí-la, ou transfira a responsabilidade pelos prontuários."
        ));
    }

    auth.logout().await?;
    user.delete().await?;

    inertia.clear_history();

    Ok(Redirect::to("/"))
}
