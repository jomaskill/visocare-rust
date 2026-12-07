use std::collections::HashMap;

use laravel::console::{Console, command};
use laravel::model::update;

use crate::models::User;

/// Marca contas existentes como beta tester pelo e-mail.
///
/// Only `beta_tester_at` moves, as from the admin screen: the Spatie `beta`
/// role is left alone. One unknown address fails the whole run before
/// anything is written.
#[command("users:stamp-beta")]
pub async fn stamp_beta_testers(
    /// E-mails das contas a marcar.
    #[arg(required = true)]
    emails: Vec<String>,
    /// Mostra o que seria feito sem gravar.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let mut normalized: Vec<String> = Vec::new();

    for email in emails {
        let email = email.trim().to_lowercase();

        if !normalized.contains(&email) {
            normalized.push(email);
        }
    }

    let mut users: HashMap<String, User> = User::query()
        .filter(User::email.is_in(normalized.iter().map(String::as_str)))
        .get()
        .await?
        .into_iter()
        .map(|user| (user.email.clone(), user))
        .collect();

    let unknown: Vec<&str> = normalized
        .iter()
        .filter(|email| !users.contains_key(*email))
        .map(String::as_str)
        .collect();

    if !unknown.is_empty() {
        console.error(format!("Conta(s) não encontrada(s): {}", unknown.join(", ")));

        return Ok(1);
    }

    let mut stamped = 0;
    let mut skipped = 0;

    for email in &normalized {
        let Some(mut user) = users.remove(email) else {
            continue;
        };

        if user.beta_tester_at.is_some() {
            console.line(format!("{} já é beta tester.", user.email));
            skipped += 1;

            continue;
        }

        if dry_run {
            console.line(format!("{} seria marcado como beta tester.", user.email));
            stamped += 1;

            continue;
        }

        update!(user {
            beta_tester_at: laravel::now()
        })
        .await?;
        console.line(format!("{} marcado como beta tester.", user.email));
        stamped += 1;
    }

    console.info(if dry_run {
        format!("{stamped} conta(s) seriam marcadas, {skipped} já marcada(s).")
    } else {
        format!("{stamped} conta(s) marcada(s), {skipped} já marcada(s).")
    });

    Ok(0)
}
