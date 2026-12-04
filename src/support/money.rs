/// Cents as Brazilian reais: `R$ 1.234,56`.
pub fn brl(cents: i32) -> String {
    let reais = (cents / 100).to_string();
    let mut grouped = String::new();

    for (position, digit) in reais.chars().enumerate() {
        if position > 0 && (reais.len() - position).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }

    format!("R$ {grouped},{:02}", cents % 100)
}

/// Reads a typed pt-BR amount, such as `1.200,00`, `1200` or the legacy
/// `350.00`, as cents.
///
/// With a comma, every dot groups thousands. Without one, a dot groups
/// thousands only when there are several, or three digits follow the last
/// one (`1.200`); otherwise it is the decimal point.
pub fn cents(input: &str) -> Option<i64> {
    let clean: String = input
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, ',' | '.'))
        .collect();

    let decimal = if clean.contains(',') {
        clean.replace('.', "").replace(',', ".")
    } else if clean.matches('.').count() > 1 || groups_thousands(&clean) {
        clean.replace('.', "")
    } else {
        clean
    };

    let (reais, fraction) = decimal.split_once('.').unwrap_or((&decimal, ""));

    if (reais.is_empty() && fraction.is_empty()) || fraction.contains('.') {
        return None;
    }

    let reais: i64 = if reais.is_empty() { 0 } else { reais.parse().ok()? };
    let mut centavos: i64 = format!("{fraction:0<2}")[..2].parse().ok()?;

    if fraction.as_bytes().get(2).is_some_and(|digit| *digit >= b'5') {
        centavos += 1;
    }

    reais.checked_mul(100)?.checked_add(centavos)
}

fn groups_thousands(clean: &str) -> bool {
    clean.rsplit_once('.').is_some_and(|(_, tail)| tail.len() == 3)
}

#[cfg(test)]
mod tests {
    use super::{brl, cents};

    #[test]
    fn prices_read_as_reais() {
        assert_eq!(brl(0), "R$ 0,00");
        assert_eq!(brl(5), "R$ 0,05");
        assert_eq!(brl(45_000), "R$ 450,00");
        assert_eq!(brl(123_456_789), "R$ 1.234.567,89");
    }

    #[test]
    fn masked_amounts_read_as_cents() {
        assert_eq!(cents("2.450,00"), Some(245_000));
        assert_eq!(cents("1.234.567,89"), Some(123_456_789));
        assert_eq!(cents("35,00"), Some(3_500));
        assert_eq!(cents("0,05"), Some(5));
        assert_eq!(cents("R$ 1.500,5"), Some(150_050));
    }

    #[test]
    fn plain_and_legacy_amounts_read_as_cents() {
        assert_eq!(cents("1200"), Some(120_000));
        assert_eq!(cents("350.00"), Some(35_000));
        assert_eq!(cents("1.200"), Some(120_000));
        assert_eq!(cents("1.200.000"), Some(120_000_000));
        assert_eq!(cents("9.999"), Some(999_900));
    }

    #[test]
    fn a_third_decimal_rounds_half_up() {
        assert_eq!(cents("10,005"), Some(1_001));
        assert_eq!(cents("10,004"), Some(1_000));
    }

    #[test]
    fn text_without_an_amount_reads_as_nothing() {
        assert_eq!(cents(""), None);
        assert_eq!(cents("R$"), None);
        assert_eq!(cents("1,2,3"), None);
    }
}
