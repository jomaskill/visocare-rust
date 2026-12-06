use laravel::time::civil;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

/// The greeting a professional starts a WhatsApp chat with from a patient row.
pub const GREETING: &str = "Olá! Tudo bem? Podemos conversar?";

const WEEKDAY_CLAUSES: [&str; 7] = [
    "na segunda",
    "na terça",
    "na quarta",
    "na quinta",
    "na sexta",
    "no sábado",
    "no domingo",
];

/// The message that asks a patient to confirm a visit on `day` at `time`.
/// It names neither the patient nor the procedure, so a wrong number learns
/// nothing.
pub fn confirmation_text(day: civil::Date, time: Option<&str>, today: civil::Date) -> String {
    let date = format!("{:02}/{:02}", day.day(), day.month());

    let day_clause = if day.yesterday().is_ok_and(|eve| eve == today) {
        format!("amanhã, {date}")
    } else {
        let weekday = usize::try_from(day.weekday().to_monday_zero_offset()).unwrap_or_default();
        format!("{}, {date}", WEEKDAY_CLAUSES[weekday])
    };

    let time_clause = time.map(|time| format!(", às {time}")).unwrap_or_default();

    format!("Olá! Passando para confirmar seu horário {day_clause}{time_clause}. Podemos confirmar?")
}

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

/// PHP's `rawurlencode`, which the Livewire app builds these links with: it
/// leaves `-`, `_`, `.` and `~` as they are.
const RAW_URL_ENCODE: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'~');

/// A `wa.me` link that opens a chat with the number and the text typed in.
pub fn url(digits: &str, text: &str) -> String {
    format!("https://wa.me/55{digits}?text={}", encode(text))
}

/// A `wa.me` link with the text typed in, leaving the chat to pick.
pub fn text_url(text: &str) -> String {
    format!("https://wa.me/?text={}", encode(text))
}

fn encode(text: &str) -> String {
    utf8_percent_encode(text, RAW_URL_ENCODE).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_encoded_as_phps_rawurlencode_encodes_it() {
        assert_eq!(
            url("31999990001", "Olá! amanhã, 18/09 às 14:00. a-b_c~d"),
            "https://wa.me/5531999990001?text=Ol%C3%A1%21%20amanh%C3%A3%2C%2018%2F09%20%C3%A0s%2014%3A00.%20a-b_c~d",
        );
        assert_eq!(text_url("viso.test"), "https://wa.me/?text=viso.test");
    }

    #[test]
    fn only_brazilian_landlines_and_mobiles_are_usable() {
        assert_eq!(usable_digits("(31) 99999-0001").as_deref(), Some("31999990001"));
        assert_eq!(usable_digits("+55 31 3333-0001").as_deref(), Some("3133330001"));
        assert_eq!(usable_digits("99999-0001"), None);
        assert_eq!(usable_digits(""), None);
    }

    const WEDNESDAY: civil::Date = civil::date(2026, 9, 16);
    const THURSDAY: civil::Date = civil::date(2026, 9, 17);

    #[test]
    fn a_visit_tomorrow_is_confirmed_for_amanha() {
        assert_eq!(
            confirmation_text(civil::date(2026, 9, 18), Some("14:00"), THURSDAY),
            "Olá! Passando para confirmar seu horário amanhã, 18/09, às 14:00. Podemos confirmar?",
        );
        assert_eq!(
            confirmation_text(civil::date(2026, 9, 18), None, THURSDAY),
            "Olá! Passando para confirmar seu horário amanhã, 18/09. Podemos confirmar?",
        );
    }

    #[test]
    fn a_later_visit_names_its_weekday() {
        for (day, clause) in [
            (civil::date(2026, 9, 21), "na segunda, 21/09"),
            (civil::date(2026, 9, 22), "na terça, 22/09"),
            (civil::date(2026, 9, 23), "na quarta, 23/09"),
            (civil::date(2026, 9, 24), "na quinta, 24/09"),
            (civil::date(2026, 9, 25), "na sexta, 25/09"),
            (civil::date(2026, 9, 19), "no sábado, 19/09"),
            (civil::date(2026, 9, 20), "no domingo, 20/09"),
        ] {
            assert_eq!(
                confirmation_text(day, Some("14:00"), WEDNESDAY),
                format!("Olá! Passando para confirmar seu horário {clause}, às 14:00. Podemos confirmar?"),
            );
        }
    }

    #[test]
    fn the_text_is_encoded() {
        assert_eq!(
            url("31999990001", "Olá! Tudo bem?"),
            "https://wa.me/5531999990001?text=Ol%C3%A1%21%20Tudo%20bem%3F",
        );
    }
}
