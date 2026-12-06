use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::User;
use crate::support::signing_links::{self, Origin, ShareVerdict};

/// The link a tap on a known issuance should send, answered at tap time: a
/// page can sit open long after its link has run out.
///
/// A link that still works comes straight back. Only running out of time
/// earns a replacement, and another live link for the same document is
/// preferred to minting one. Revocation and a completed signature are
/// decisions, not accidents, so those answer no link at all.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(ulid): Params<String>,
    request: Request,
) -> laravel::Result<Json<Value>> {
    let none = Json(json!({ "link": null, "notice": null }));

    let Some((issuance, patient)) = signing_links::owned_issuance(&user, &ulid).await? else {
        return Ok(none);
    };

    if issuance.is_usable() {
        return Ok(Json(json!({ "link": issuance.share_link()?, "notice": null })));
    }

    if issuance.is_revoked() || issuance.consumed_at.is_some() {
        return Ok(none);
    }

    if let Some(alive) = signing_links::latest_active(patient.id, &issuance.document_type, issuance.model_id).await? {
        return Ok(Json(json!({ "link": alive.share_link()?, "notice": null })));
    }

    let notice = match signing_links::authorize(&patient, &issuance.document_type, issuance.model_id).await? {
        ShareVerdict::Signed => return Ok(none),
        ShareVerdict::Allowed { notice } => notice,
    };

    let (replacement, url) = signing_links::issue(
        &user,
        &patient,
        &issuance.document_type,
        issuance.model_id,
        &Origin::of(&request),
    )
    .await?;

    Ok(Json(json!({
        "link": { "ulid": replacement.ulid.to_string(), "url": url },
        "notice": notice,
    })))
}
