use laravel::crypt;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;
use crate::support::google::CalendarError;
use crate::support::google::oauth::{self, CALENDAR_SCOPE};

/// A professional's Google Calendar grant. The token columns hold what
/// Laravel's `encrypted` cast writes (`Crypt::encryptString` with
/// `APP_KEY`), so both apps read each other's rows; read them through the
/// accessors below, never the raw fields.
#[model]
pub struct GoogleCalendarConnection {
    pub id: i64,
    pub user_id: i64,
    pub google_subject: Option<String>,
    pub google_account_email: Option<String>,
    #[serde(skip)]
    pub access_token: String,
    #[serde(skip)]
    pub refresh_token: String,
    pub access_token_expires_at: Timestamp,
    pub granted_scopes: String,
    pub google_calendar_id: Option<String>,
    #[serde(skip)]
    pub sync_token: Option<String>,
    pub channel_id: Option<String>,
    pub channel_resource_id: Option<String>,
    #[serde(skip)]
    pub channel_token: Option<String>,
    pub channel_expires_at: Option<Timestamp>,
    pub status: GoogleCalendarConnectionStatus,
    pub status_changed_at: Option<Timestamp>,
    pub last_synced_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl GoogleCalendarConnection {
    /// A token this close to expiring is refreshed rather than handed out.
    const EXPIRY_MARGIN_SECONDS: i64 = 60;

    pub async fn for_user(user: &User) -> laravel::Result<Option<Self>> {
        Self::query().filter(Self::user_id.eq(user.id)).first().await
    }

    pub fn is_active(&self) -> bool {
        self.status == GoogleCalendarConnectionStatus::Active
    }

    pub fn is_synced(&self) -> bool {
        self.is_active() && self.google_calendar_id.is_some()
    }

    pub fn decrypted_access_token(&self) -> laravel::Result<String> {
        crypt::decrypt_string(&self.access_token)
    }

    pub fn decrypted_refresh_token(&self) -> laravel::Result<String> {
        crypt::decrypt_string(&self.refresh_token)
    }

    /// Like the tokens, the sync token and channel token are stored the way
    /// Laravel's `encrypted` cast writes them.
    pub fn decrypted_sync_token(&self) -> laravel::Result<Option<String>> {
        self.sync_token.as_deref().map(crypt::decrypt_string).transpose()
    }

    pub fn decrypted_channel_token(&self) -> laravel::Result<Option<String>> {
        self.channel_token.as_deref().map(crypt::decrypt_string).transpose()
    }

    pub fn scopes(&self) -> Vec<String> {
        serde_json::from_str(&self.granted_scopes).unwrap_or_default()
    }

    /// An access token good for at least another minute, refreshing and
    /// storing a new one when needed. A revoked grant pauses the connection
    /// and fails with [`CalendarError::AccessRevoked`].
    pub async fn fresh_access_token(&mut self) -> laravel::Result<String> {
        let margin = laravel::now().plus(Self::EXPIRY_MARGIN_SECONDS.seconds()).timestamp();

        if self.access_token_expires_at > margin {
            return self.decrypted_access_token();
        }

        let token = match oauth::refresh_access_token(&self.decrypted_refresh_token()?).await {
            Ok(token) => token,
            Err(error @ CalendarError::AccessRevoked(_)) => {
                self.pause(GoogleCalendarConnectionStatus::Paused).await?;

                return Err(error.into());
            }
            Err(error) => return Err(error.into()),
        };

        update!(self {
            access_token: crypt::encrypt_string(&token.access_token)?,
            refresh_token: crypt::encrypt_string(&token.refresh_token)?,
            access_token_expires_at: laravel::now().plus(token.expires_in.seconds()).timestamp(),
        })
        .await?;

        Ok(token.access_token)
    }

    /// Stops syncing with the given status. A deleted calendar also drops
    /// its sync token and push channel, which died with it.
    pub async fn pause(&mut self, status: GoogleCalendarConnectionStatus) -> laravel::Result<()> {
        if status == GoogleCalendarConnectionStatus::CalendarDeleted {
            update!(self {
                status: status,
                status_changed_at: laravel::now(),
                sync_token: None::<String>,
                channel_id: None::<String>,
                channel_resource_id: None::<String>,
                channel_token: None::<String>,
                channel_expires_at: None::<Timestamp>,
            })
            .await
        } else {
            update!(self {
                status: status,
                status_changed_at: laravel::now(),
            })
            .await
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum GoogleCalendarConnectionStatus {
    Active,
    Paused,
    CalendarDeleted,
}

#[factory(GoogleCalendarConnection)]
pub struct GoogleCalendarConnectionFactory;

impl GoogleCalendarConnectionFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<GoogleCalendarConnection> {
        let scopes = serde_json::to_string(&["openid", "email", CALENDAR_SCOPE]).expect("scopes serialize");

        create!(GoogleCalendarConnection {
            user: User::factory(),
            access_token: crypt::encrypt_string("access-token").expect("APP_KEY is set"),
            refresh_token: crypt::encrypt_string("refresh-token").expect("APP_KEY is set"),
            access_token_expires_at: laravel::now().plus(1.hours()).timestamp(),
            granted_scopes: scopes,
            status: GoogleCalendarConnectionStatus::Active,
        })
    }
}
