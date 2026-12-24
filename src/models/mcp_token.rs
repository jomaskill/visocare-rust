use laravel::db::{Condition, Json};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::User;

/// A credential a professional gives Claude so it can act on their account.
///
/// The token itself is shown once and never stored.
#[model]
pub struct McpToken {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub token_hint: String,
    pub scopes: Json<Vec<McpScope>>,
    pub expires_at: Timestamp,
    pub last_used_at: Option<Timestamp>,
    pub revoked_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl McpToken {
    /// Lets a leaked token be recognised for what it is.
    pub const PREFIX: &str = "visocare_";

    pub const VALID_FOR_DAYS: i64 = 90;

    /// Creates a token and returns it with its plain text, which cannot be
    /// read again.
    pub async fn issue(user: &User, name: &str, scopes: Vec<McpScope>) -> laravel::Result<(Self, String)> {
        let plain_text = format!("{}{}", Self::PREFIX, laravel::str::random(40));

        let token = create!(McpToken {
            user: user,
            name: name,
            token_hash: Self::hash(&plain_text),
            token_hint: &plain_text[plain_text.len() - 4..],
            scopes: Json(scopes),
            expires_at: laravel::now().plus(Self::VALID_FOR_DAYS.days()).timestamp(),
        })
        .await?;

        Ok((token, plain_text))
    }

    /// The token is long and random, so it needs no password hashing.
    pub fn hash(plain_text: &str) -> String {
        hex::encode(Sha256::digest(plain_text))
    }

    pub fn unrevoked() -> Condition {
        McpToken::revoked_at.is_null()
    }

    pub fn is_usable(&self) -> bool {
        self.revoked_at.is_none() && self.expires_at.is_future()
    }

    pub fn allows(&self, scope: McpScope) -> bool {
        self.scopes.contains(&scope)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum McpScope {
    Read,
    Write,
}

#[factory(McpToken)]
pub struct McpTokenFactory;

impl McpTokenFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<McpToken> {
        create!(McpToken {
            user: User::factory(),
            name: "MacBook",
            token_hash: McpToken::hash(&fake.uuid().to_string()),
            token_hint: "a1b2",
            scopes: Json(vec![McpScope::Read]),
            expires_at: laravel::now().plus(McpToken::VALID_FOR_DAYS.days()).timestamp(),
        })
    }

    pub fn revoked(self) -> Self {
        self.state(|token, _| token.revoked_at(laravel::now()))
    }

    pub fn expired(self) -> Self {
        self.state(|token, _| token.expires_at(laravel::now().minus(1.days()).timestamp()))
    }
}
