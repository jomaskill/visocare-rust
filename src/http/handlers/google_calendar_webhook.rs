use laravel::prelude::*;

use crate::actions::google_calendar_push::{self, Notification, NotificationRejected};

/// Google's ping that a watched calendar changed. The body is empty; the
/// headers name the channel and carry the token VisoCare gave it. A ping
/// missing any of them is malformed (400), one whose token or resource does
/// not match its channel is refused (403), and anything else is
/// acknowledged (204) so Google keeps the channel open.
pub async fn store(request: Request) -> laravel::Result<StatusCode> {
    let header = |name: &str| {
        request
            .header(name)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };

    let (Some(channel_id), Some(channel_token), Some(resource_id), Some(resource_state)) = (
        header("x-goog-channel-id"),
        header("x-goog-channel-token"),
        header("x-goog-resource-id"),
        header("x-goog-resource-state"),
    ) else {
        return Ok(StatusCode::BAD_REQUEST);
    };

    let notification = Notification {
        channel_id,
        channel_token,
        resource_id,
        resource_state,
    };

    match google_calendar_push::accept_notification(&notification).await {
        Ok(_) => Ok(StatusCode::NO_CONTENT),
        Err(error) if error.downcast_ref::<NotificationRejected>().is_some() => {
            laravel::report(error);

            Ok(StatusCode::FORBIDDEN)
        }
        Err(error) => Err(error),
    }
}
