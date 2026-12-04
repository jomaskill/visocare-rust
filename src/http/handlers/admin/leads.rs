use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Dates;
use serde::Serialize;

use crate::http::handlers::admin::short;
use crate::models::{Lead, LeadStatus};
use crate::support::invitations;

#[laravel::query]
#[derive(Serialize)]
pub struct LeadFilters {
    #[validate(one_of("novo", "convidado", "cadastrado"))]
    pub status: Option<LeadStatus>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LeadRow {
    id: i64,
    name: String,
    profession: &'static str,
    whatsapp: String,
    email: String,
    interested_in_nudges: bool,
    created_at: Option<String>,
    status: LeadStatus,
    status_label: &'static str,
    registered_at: Option<String>,
    invite_expires_at: Option<String>,
    invite_is_valid: bool,
}

/// A missing or tampered `status` lists every lead, as the PHP `todos` does.
/// Inviting a lead waits for its own piece.
pub async fn index(Query(filters): Query<LeadFilters>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Leads").hidden_from_robots());

    let leads = Lead::query()
        .filter(filters.status.map(|status| Lead::status.eq(status)))
        .order_by(Lead::created_at.desc())
        .order_by(Lead::id.desc())
        .paginate(25)
        .await?
        .appends(&filters)
        .map(row);

    Ok(inertia::render(
        "admin/Leads",
        props! {
            leads,
            status => filters.status,
        },
    ))
}

fn row(lead: Lead) -> LeadRow {
    LeadRow {
        id: lead.id,
        profession: lead.profession.label(),
        whatsapp: invitations::format_phone(&lead.whatsapp),
        interested_in_nudges: lead.interested_in_nudges,
        created_at: lead.created_at.and_then(short),
        status: lead.status,
        status_label: lead.status.label(),
        registered_at: lead.registered_at.and_then(short),
        invite_expires_at: lead.invite_expires_at.and_then(short),
        invite_is_valid: lead.invite_expires_at.is_some_and(|moment| moment.is_future()),
        name: lead.name,
        email: lead.email,
    }
}
