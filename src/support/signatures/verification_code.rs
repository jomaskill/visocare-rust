//! The human-facing handle on a signed document: printed on the PDF, read out
//! over the phone, typed into the public verification page.
//!
//! Twelve characters of the Crockford alphabet, which leaves out I, L, O and
//! U so nothing is misheard as a digit and nothing spells a word. That is 60
//! bits, out of enumeration's reach behind the endpoint's rate limit.

use crate::models::SignatureEvent;
use crate::support::ulid::Ulid;

const LENGTH: usize = 12;

/// A code no signature event is using yet.
pub async fn generate() -> laravel::Result<String> {
    loop {
        let code = random();

        if !SignatureEvent::query()
            .filter(SignatureEvent::verification_code.eq(code.as_str()))
            .exists()
            .await?
        {
            return Ok(code);
        }
    }
}

/// Twelve random symbols. A ULID ends in 80 bits from the operating system's
/// secure generator, already written in the same Crockford alphabet, so its
/// last twelve characters are 60 uniformly random bits.
pub fn random() -> String {
    let ulid = Ulid::generate();
    let symbols = ulid.as_str();

    symbols[symbols.len() - LENGTH..].to_owned()
}

/// What a reader typed, uppercased with separators dropped.
pub fn normalize(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_uppercase())
        .collect()
}

/// `XXXX-XXXX-XXXX`, so it can be read out loud without losing your place.
pub fn format(code: &str) -> String {
    code.as_bytes()
        .chunks(4)
        .map(|chunk| String::from_utf8_lossy(chunk))
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALPHABET: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";

    #[test]
    fn codes_are_twelve_unambiguous_symbols() {
        for _ in 0..200 {
            let code = random();

            assert_eq!(code.len(), LENGTH);
            assert!(code.chars().all(|symbol| ALPHABET.contains(symbol)), "{code}");
        }
    }

    #[test]
    fn consecutive_codes_differ() {
        assert_ne!(random(), random());
    }

    #[test]
    fn input_is_normalized() {
        assert_eq!(normalize(" abcd-2345 efgh "), "ABCD2345EFGH");
        assert_eq!(normalize(""), "");
    }

    #[test]
    fn codes_are_grouped_in_fours() {
        assert_eq!(format("ABCD2345EFGH"), "ABCD-2345-EFGH");
    }
}
