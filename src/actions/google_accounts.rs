//! Who a Google account belongs to: signing in with it, and linking it to a
//! professional. The permanent key is Google's `sub`; the only lookup by
//! e-mail is the verified-e-mail auto-link on sign-in.

use laravel::db;
use laravel::mail;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::mail::GoogleAccountConnected;
use crate::models::{OAuthIdentity, OAuthProvider, User};
use crate::support::google::Identity;
use crate::support::{legal_time, two_factor};

/// What a Google sign-in decided. Refused names no one, so the callback
/// never learns which account a refused `sub` might have matched.
#[derive(Debug)]
pub enum SignIn {
    Authenticated(User),
    /// Google replaces only the password: two-factor still applies.
    TwoFactorChallenge(User),
    Refused,
}

/// A link refused because of who already owns what, telling the
/// professional which side of the conflict is theirs to resolve.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum AlreadyLinked {
    #[error("Esta conta Google já está conectada a outra conta VisoCare.")]
    ToAnotherProfessional,
    #[error("Sua conta já tem uma conta Google conectada. Desconecte-a antes de conectar outra.")]
    ProfessionalAlreadyConnected,
}

/// Resolves the professional behind a Google identity, by `sub` first and
/// then by a verified e-mail auto-link. The caller logs a professional in
/// on [`SignIn::Authenticated`]; nobody is logged in here.
pub async fn authenticate(identity: &Identity) -> laravel::Result<SignIn> {
    let user_id = match OAuthIdentity::google_by_subject(&identity.subject).await? {
        Some(linked) => Some(linked.user_id),
        None => link_by_verified_email(identity).await?.map(|user| user.id),
    };

    // Re-read, so a professional disabled while the link was written is refused...
    let user = match user_id {
        Some(id) => User::find(id).await?,
        None => None,
    };

    let Some(user) = user else {
        return Ok(SignIn::Refused);
    };

    if user.disabled_at.is_some() {
        return Ok(SignIn::Refused);
    }

    if two_factor::is_enabled(&user) {
        return Ok(SignIn::TwoFactorChallenge(user));
    }

    Ok(SignIn::Authenticated(user))
}

/// Links a verified e-mail to exactly one active professional who has no
/// Google account yet and did not disconnect one, and tells them by e-mail.
/// The link and the mail share one transaction: a mail that fails undoes the
/// link. Every refusal, a lost race included, is `None`.
pub async fn link_by_verified_email(identity: &Identity) -> laravel::Result<Option<User>> {
    let Some(email) = identity
        .email
        .as_deref()
        .filter(|email| identity.email_verified && !email.is_empty())
    else {
        return Ok(None);
    };

    let email = email.to_lowercase();

    let mut matches = User::query()
        .filter(db::raw!("lower(email) = {email}"))
        .limit(2)
        .get()
        .await?;

    if matches.len() != 1 {
        return Ok(None);
    }

    let mut user = matches.remove(0);

    if user.disabled_at.is_some() || user.google_auto_link_blocked_at.is_some() {
        return Ok(None);
    }

    if OAuthIdentity::google_for(&user).await?.is_some() {
        return Ok(None);
    }

    let linked = db::transaction(async |_| {
        let row = link(&mut user, identity).await?;

        mail::to(&user)
            .send(GoogleAccountConnected {
                name: user.name.clone(),
                google_email: row.provider_email.clone().unwrap_or_else(|| email.clone()),
                connected_at: legal_time::legal(row.linked_at)?,
                settings_url: format!(
                    "{}#conta-google",
                    route!(crate::http::handlers::settings::profile::show)?
                ),
            })
            .await?;

        Ok(())
    })
    .await;

    match linked {
        Ok(()) => Ok(Some(user)),
        Err(error) if error.downcast_ref::<AlreadyLinked>().is_some() || db::is_unique_violation(&error) => Ok(None),
        Err(error) => {
            laravel::report(error);

            Ok(None)
        }
    }
}

/// Links a Google identity to a professional. Relinking the same account is
/// a no-op; anything else already linked is refused with [`AlreadyLinked`].
/// Only a fresh link lifts the auto-link block a disconnect set.
pub async fn link(user: &mut User, identity: &Identity) -> laravel::Result<OAuthIdentity> {
    if let Some(existing) = OAuthIdentity::google_by_subject(&identity.subject).await? {
        return resolve_conflict(user, existing);
    }

    if OAuthIdentity::google_for(user).await?.is_some() {
        return Err(AlreadyLinked::ProfessionalAlreadyConnected.into());
    }

    let created = db::transaction(async |_| {
        let row = create!(OAuthIdentity {
            user_id: user.id,
            provider: OAuthProvider::Google,
            provider_subject: identity.subject.as_str(),
            provider_email: identity.email.as_deref().filter(|_| identity.email_verified),
            linked_at: laravel::now(),
        })
        .await?;

        if user.google_auto_link_blocked_at.is_some() {
            update!(user {
                google_auto_link_blocked_at: None::<Timestamp>
            })
            .await?;
        }

        Ok(row)
    })
    .await;

    match created {
        Ok(row) => Ok(row),
        // Two callbacks can both pass the checks above; re-read which one won...
        Err(error) if db::is_unique_violation(&error) => {
            if let Some(winner) = OAuthIdentity::google_by_subject(&identity.subject).await? {
                return resolve_conflict(user, winner);
            }

            if OAuthIdentity::google_for(user).await?.is_some() {
                return Err(AlreadyLinked::ProfessionalAlreadyConnected.into());
            }

            Err(error)
        }
        Err(error) => Err(error),
    }
}

/// Removes the professional's own Google identity, never anyone else's, and
/// blocks the verified e-mail auto-link until they reconnect from settings.
/// The password is untouched, so e-mail and password sign-in keeps working.
/// Returns whether there was anything to remove.
pub async fn unlink(user: &mut User) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let removed = OAuthIdentity::query()
            .filter(OAuthIdentity::user_id.eq(user.id))
            .filter(OAuthIdentity::provider.eq(OAuthProvider::Google))
            .delete()
            .await?
            > 0;

        if removed {
            update!(user {
                google_auto_link_blocked_at: laravel::now()
            })
            .await?;
        }

        Ok(removed)
    })
    .await
}

fn resolve_conflict(user: &User, existing: OAuthIdentity) -> laravel::Result<OAuthIdentity> {
    if existing.user_id == user.id {
        return Ok(existing);
    }

    Err(AlreadyLinked::ToAnotherProfessional.into())
}
