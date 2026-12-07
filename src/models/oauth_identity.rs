use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

/// A professional's linked external identity, Google today. Who owns an
/// account is decided by the provider's `sub`, never by e-mail.
#[model(table = "oauth_identities")]
pub struct OAuthIdentity {
    pub id: i64,
    pub user_id: i64,
    pub provider: OAuthProvider,
    pub provider_subject: String,
    pub provider_email: Option<String>,
    pub linked_at: Timestamp,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl OAuthIdentity {
    pub async fn google_by_subject(subject: &str) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::provider.eq(OAuthProvider::Google))
            .filter(Self::provider_subject.eq(subject))
            .first()
            .await
    }

    pub async fn google_for(user: &User) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::provider.eq(OAuthProvider::Google))
            .filter(Self::user_id.eq(user.id))
            .first()
            .await
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum OAuthProvider {
    Google,
}

#[factory(OAuthIdentity)]
pub struct OAuthIdentityFactory;

impl OAuthIdentityFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<OAuthIdentity> {
        create!(OAuthIdentity {
            user: User::factory(),
            provider: OAuthProvider::Google,
            provider_subject: fake.number(100_000_000_000_000_000_i64..i64::MAX).to_string(),
            provider_email: fake.unique().email(),
            linked_at: laravel::now(),
        })
    }
}
