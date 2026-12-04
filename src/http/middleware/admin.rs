use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::{AdminPolicy, User};

/// The PHP app's `admin` route middleware: anyone but an admin gets a 403.
#[middleware]
pub async fn ensure_user_is_admin(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    auth.authorize(AdminPolicy::access, ()).await?;

    Ok(next.run(request).await)
}
