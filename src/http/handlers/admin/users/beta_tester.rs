use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::User;

/// Only `beta_tester_at` moves; the Spatie `beta` role is left as it is. An
/// admin may mark themselves, but never another admin.
pub async fn store(Authenticated(admin): Authenticated<User>, mut user: User) -> laravel::Result<Redirect> {
    if user.id != admin.id && user.is_admin().await? {
        return Ok(Redirect::back());
    }

    update!(user {
        beta_tester_at: laravel::now()
    })
    .await?;

    inertia::flash("toast", "Usuário marcado como beta tester.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(admin): Authenticated<User>, mut user: User) -> laravel::Result<Redirect> {
    if user.id != admin.id && user.is_admin().await? {
        return Ok(Redirect::back());
    }

    update!(user {
        beta_tester_at: None::<Timestamp>
    })
    .await?;

    inertia::flash("toast", "Usuário removido do programa beta.")?;

    Ok(Redirect::back())
}
