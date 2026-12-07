//! How an instant is written down when it has to stand up in court.
//!
//! Instants are stored in UTC and read by people in Brazil. Printing a bare
//! "08/09/2026 01:30" for a signature applied at 22:30 on the 7th in Brasília
//! does not just look wrong — it puts a date on the document the signer can
//! truthfully deny. So every printed time carries its zone...

use laravel::time::{Dates, Timestamp};

pub const TIMEZONE: &str = "America/Sao_Paulo";
pub const ZONE_LABEL: &str = "horário de Brasília";

/// `07/09/2026 19:30:15 (horário de Brasília)`
pub fn legal(moment: Timestamp) -> laravel::Result<String> {
    let local = moment.in_tz(TIMEZONE)?;

    Ok(format!("{} ({ZONE_LABEL})", local.format("%d/%m/%Y %H:%M:%S")))
}

/// `2026-09-07T22:30:15Z`, the form that cannot be misread.
pub fn iso(moment: Timestamp) -> String {
    moment.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// `07 de setembro de 2026`, the date line under a signature.
pub fn date_line(moment: Timestamp) -> laravel::Result<String> {
    Ok(crate::support::dates::long(moment.in_tz(TIMEZONE)?.date()))
}
