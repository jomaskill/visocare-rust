use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::{Value, json};

use crate::models::{Patient, User};
use crate::support::signing_links::{self, Origin, ShareVerdict};

pub mod deliveries;
pub mod documents;
pub mod refresh;

/// The document a share button sends a link for, named by the public
/// signing route's own `type` segment and the document's id.
#[laravel::input]
#[validate(authenticated)]
pub struct DocumentLink {
    #[validate(required.message("É obrigatória a indicação de um valor para o campo :attribute."), max_length(64).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub document_type: String,
    #[validate(required.message("É obrigatória a indicação de um valor para o campo :attribute."))]
    pub model_id: i64,
}

/// The link a tap on a document sends: the live one, or a new one issued on
/// this very tap when none is live. A signed document answers no link, which
/// is the ordinary outcome of a patient signing while the page is open.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    input: ValidRequest<DocumentLink>,
) -> laravel::Result<Json<Value>> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    let origin = Origin::of(input.request());
    let (document, _) = input.into_parts();

    let notice = match signing_links::authorize(&patient, &document.document_type, document.model_id).await? {
        ShareVerdict::Signed => return Ok(Json(json!({ "link": null, "notice": null }))),
        ShareVerdict::Allowed { notice } => notice,
    };

    let link =
        signing_links::issue_or_reuse(&user, &patient, &document.document_type, document.model_id, &origin).await?;

    Ok(Json(json!({ "link": link, "notice": notice })))
}
