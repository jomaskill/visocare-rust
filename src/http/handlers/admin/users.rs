use laravel::auth::Authenticated;
use laravel::db::{self, col};
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use serde::Serialize;

use crate::http::handlers::admin::short;
use crate::models::{Invitation, LeadStatus, User};
use crate::support::invitations;

pub mod beta_tester;
pub mod suspension;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UserRow {
    id: i64,
    name: String,
    email: String,
    initials: String,
    is_admin: bool,
    is_beta_tester: bool,
    is_disabled: bool,
    can_toggle_beta_tester: bool,
    can_toggle_disabled: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InvitationRow {
    id: i64,
    recipient_name: String,
    recipient_email: String,
    phone: Option<String>,
    sent_at: Option<String>,
    expires_at: Option<String>,
    is_expired: bool,
    status_label: &'static str,
    can_resend: bool,
}

/// Every account, unpaginated as in the PHP screen, plus the history of
/// invites the admins have sent.
pub async fn index(Authenticated(admin): Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Usuários").hidden_from_robots());

    let admin_ids = admin_ids().await?;

    let users: Vec<UserRow> = User::query()
        .order_by(User::name)
        .get()
        .await?
        .into_iter()
        .map(|user| {
            let is_admin = admin_ids.contains(&user.id);
            let is_self = user.id == admin.id;

            UserRow {
                initials: user.initials(),
                is_beta_tester: user.beta_tester_at.is_some(),
                is_disabled: user.disabled_at.is_some(),
                can_toggle_beta_tester: is_self || !is_admin,
                can_toggle_disabled: !is_self && !is_admin,
                is_admin,
                id: user.id,
                name: user.name,
                email: user.email,
            }
        })
        .collect();

    let invitations = Invitation::query()
        .with(Invitation::lead)
        .order_by(Invitation::sent_at.desc())
        .order_by(Invitation::id.desc())
        .paginate(25)
        .page_name("invitationsPage")
        .await?
        .map(invitation_row);

    Ok(inertia::render("admin/Users", props! { users, invitations }))
}

/// Spatie's `hasRole('admin')` for every user at once.
async fn admin_ids() -> laravel::Result<Vec<i64>> {
    db::table("model_has_roles")
        .join("roles", col("roles.id").eq(col("model_has_roles.role_id")))
        .filter(col("model_has_roles.model_type").eq(User::MORPH_TYPE))
        .filter(col("roles.name").eq(User::ADMIN_ROLE))
        .pluck("model_has_roles.model_id")
        .await
}

fn invitation_row(invitation: Invitation) -> InvitationRow {
    let registered = invitation
        .lead
        .as_ref()
        .is_some_and(|lead| lead.status == LeadStatus::Registered);

    InvitationRow {
        can_resend: !registered,
        id: invitation.id,
        is_expired: invitation.is_expired(),
        status_label: invitation.status_label(),
        sent_at: short(invitation.sent_at),
        expires_at: short(invitation.expires_at),
        phone: invitation.phone.as_deref().map(invitations::format_phone),
        recipient_name: invitation.recipient_name,
        recipient_email: invitation.recipient_email,
    }
}
