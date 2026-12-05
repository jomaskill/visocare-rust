use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::User;

/// A disabled account cannot sign in. No admin can be disabled from here, the
/// acting one included, so the back office always keeps someone to undo it.
pub async fn store(Authenticated(admin): Authenticated<User>, mut user: User) -> laravel::Result<Redirect> {
    if user.id == admin.id || user.is_admin().await? {
        return Ok(Redirect::back());
    }

    update!(user {
        disabled_at: laravel::now()
    })
    .await?;

    inertia::flash("toast", "Usuário desativado.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(admin): Authenticated<User>, mut user: User) -> laravel::Result<Redirect> {
    if user.id == admin.id || user.is_admin().await? {
        return Ok(Redirect::back());
    }

    update!(user {
        disabled_at: None::<Timestamp>
    })
    .await?;

    inertia::flash("toast", "Usuário reativado.")?;

    Ok(Redirect::back())
}
