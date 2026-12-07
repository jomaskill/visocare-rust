use laravel::time::{Dates, Timestamp};

use crate::support::legal_time;

pub mod invitations;
pub mod leads;
pub mod network;
pub mod reports;
pub mod users;

/// `07/09/2026 19:30` in Brasília time, the PHP `LegalTime::short`.
fn short(moment: Timestamp) -> Option<String> {
    let local = moment.in_tz(legal_time::TIMEZONE).ok()?;

    Some(local.format("%d/%m/%Y %H:%M").to_string())
}
