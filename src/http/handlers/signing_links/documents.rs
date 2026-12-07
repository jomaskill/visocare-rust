use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::http::handlers::signing_links::DocumentLink;
use crate::models::User;
use crate::support::signing_links::{self, Origin, ShareVerdict};

/// The documents centre's share tap. The page lists every patient at once, so
/// the patient comes from the document, among the professional's own; a
/// foreign or unknown document is a 404. Otherwise it answers as the patient
/// hub's tap does: the live link, a new one, or none for a signed document.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<DocumentLink>,
) -> laravel::Result<Json<Value>> {
    let origin = Origin::of(input.request());
    let (document, _) = input.into_parts();

    let (patient, verdict) =
        signing_links::authorize_from_documents(&user, &document.document_type, document.model_id).await?;

    let notice = match verdict {
        ShareVerdict::Signed => return Ok(Json(json!({ "link": null, "notice": null }))),
        ShareVerdict::Allowed { notice } => notice,
    };

    let link =
        signing_links::issue_or_reuse(&user, &patient, &document.document_type, document.model_id, &origin).await?;

    Ok(Json(json!({ "link": link, "notice": notice })))
}
