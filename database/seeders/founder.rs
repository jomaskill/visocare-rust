use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;

/// The local sign-in account, so `/login` is usable right after `migrate`.
///
/// Matched by email, so re-running the seeder keeps the existing row and its
/// password rather than inserting a second account...
#[seeder]
pub async fn founder() -> laravel::Result<()> {
    let user = User::first_or_create(
        User::email.eq("emily@visocare.com"),
        create!(User {
            name: "Emily Beatriz",
            password: "password",
            email_verified_at: laravel::now(),
            ..
        }),
    )
    .await?;

    tracing::info!(email = user.email, "sign in with the password `password`");

    Ok(())
}
