use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::User;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;

        let is_admin = match &user {
            Some(user) => user.is_admin().await?,
            None => false,
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            authenticated => user.is_some(),
            auth => user.as_ref().map(|user| json!({
                "name": user.name,
                "email": user.email,
                "initials": user.initials(),
            })),
            "isAdmin" => is_admin,
            "appTourAutoStart" => user.as_ref().is_some_and(|user| !is_admin && user.app_tour_completed_at.is_none()),
            year => laravel::now().year(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
