use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::User;

/// Finishing the tour and closing it early both land here, so it stops
/// starting on its own. Admins never see it, and the first moment is kept.
pub async fn store(Authenticated(mut user): Authenticated<User>) -> laravel::Result<Redirect> {
    if user.app_tour_completed_at.is_none() && !user.is_admin().await? {
        update!(user {
            app_tour_completed_at: laravel::now()
        })
        .await?;
    }

    Ok(Redirect::back())
}
