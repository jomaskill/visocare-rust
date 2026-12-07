use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::Valid;

use crate::models::{LinkDeliveryChannel, User};
use crate::support::signing_links;

#[laravel::input]
#[validate(authenticated)]
pub struct Delivery {
    #[validate(required.message("É obrigatória a indicação de um valor para o campo :attribute."), max_length(32).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub channel: String,
}

/// What the browser actually did with a link, once it has done it.
///
/// Both the ulid and the channel come from the browser. A link for somebody
/// else's patient answers nothing, and a channel that records no delivery
/// (an unknown one, or `displayed`) writes nothing: a fabricated delivery on
/// a document meant to be legally defensible is worse than a missing one.
/// The WhatsApp number comes from the issuance's own patient.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(ulid): Params<String>,
    Valid(delivery): Valid<Delivery>,
) -> laravel::Result<StatusCode> {
    let Some((mut issuance, patient)) = signing_links::owned_issuance(&user, &ulid).await? else {
        return Ok(StatusCode::NO_CONTENT);
    };

    let channel = serde_json::from_value::<LinkDeliveryChannel>(delivery.channel.into())
        .ok()
        .filter(|channel| channel.records_delivery());

    let Some(channel) = channel else {
        return Ok(StatusCode::NO_CONTENT);
    };

    let phone = (channel == LinkDeliveryChannel::WhatsApp)
        .then_some(patient.phone.as_deref())
        .flatten();

    signing_links::record_delivery(&mut issuance, channel, phone).await?;

    Ok(StatusCode::NO_CONTENT)
}
