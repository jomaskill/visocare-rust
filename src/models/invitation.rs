use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp};

use crate::models::{Lead, User};

/// One invite link handed to a professional, by e-mail or WhatsApp. The link
/// itself is a temporary signed URL to the registration page carrying the
/// row's id under [`Invitation::QUERY_KEY`]; nothing secret is stored here.
#[model]
pub struct Invitation {
    pub id: i64,
    pub invited_by_user_id: Option<i64>,
    pub lead_id: Option<i64>,
    pub recipient_name: String,
    pub recipient_email: String,
    pub phone: Option<String>,
    pub sent_at: Timestamp,
    pub expires_at: Timestamp,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "invited_by_user_id")]
    pub invited_by: BelongsTo<Option<User>>,
    #[belongs_to]
    pub lead: BelongsTo<Option<Lead>>,
}

impl Invitation {
    /// The query parameter the signed registration link carries the id in.
    /// Links already sent by the PHP app use this name, so it must not change.
    pub const QUERY_KEY: &str = "invitation";

    pub fn is_expired(&self) -> bool {
        !self.expires_at.is_future()
    }

    pub fn status_label(&self) -> &'static str {
        if self.is_expired() { "Expirado" } else { "Válido" }
    }
}

#[factory(Invitation)]
pub struct InvitationFactory;

impl InvitationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Invitation> {
        let now = laravel::now();

        create!(Invitation {
            invited_by: User::factory(),
            recipient_name: fake.name(),
            recipient_email: fake.unique().email(),
            sent_at: now.timestamp(),
            expires_at: now.plus(72.hours()).timestamp(),
        })
    }
}

impl Invitation {
    /// The registration link for this invite, signed with `APP_KEY` the way
    /// Laravel signs it and valid until the invite expires, so the PHP app
    /// accepts the links this one mints and the other way round.
    pub fn signed_url(&self) -> laravel::Result<String> {
        laravel::url::temporary_signed_route(
            crate::http::handlers::invite_registration::create,
            self.expires_at,
            [(Self::QUERY_KEY, self.id)],
        )
    }
}
