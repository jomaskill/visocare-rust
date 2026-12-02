use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

use crate::models::User;

#[laravel::auth::page(home)]
pub async fn show(user: Authenticated<User>) -> Page {
    head::merge(Head::new().title("Início").hidden_from_robots());

    inertia::render("Dashboard", props! { "name" => &user.name })
}
