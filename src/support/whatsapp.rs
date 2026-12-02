use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

/// The greeting a professional starts a WhatsApp chat with from a patient row.
pub const GREETING: &str = "Olá! Tudo bem? Podemos conversar?";

/// The phone's DDD and number, or `None` when it can't be dialled on
/// WhatsApp. A leading `55` country code is dropped.
pub fn usable_digits(phone: &str) -> Option<String> {
    let digits: String = phone.chars().filter(char::is_ascii_digit).collect();

    let digits = match digits.strip_prefix("55") {
        Some(national) if digits.len() > 11 => national.to_owned(),
        _ => digits,
    };

    matches!(digits.len(), 10 | 11).then_some(digits)
}

/// A `wa.me` link that opens a chat with the number and the text typed in.
pub fn url(digits: &str, text: &str) -> String {
    format!(
        "https://wa.me/55{digits}?text={}",
        utf8_percent_encode(text, NON_ALPHANUMERIC)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_brazilian_landlines_and_mobiles_are_usable() {
        assert_eq!(usable_digits("(31) 99999-0001").as_deref(), Some("31999990001"));
        assert_eq!(usable_digits("+55 31 3333-0001").as_deref(), Some("3133330001"));
        assert_eq!(usable_digits("99999-0001"), None);
        assert_eq!(usable_digits(""), None);
    }

    #[test]
    fn the_text_is_encoded() {
        assert_eq!(
            url("31999990001", "Olá! Tudo bem?"),
            "https://wa.me/5531999990001?text=Ol%C3%A1%21%20Tudo%20bem%3F",
        );
    }
}
