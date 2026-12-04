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

/// Reads a pt-BR amount such as `1.500,00`, `R$ 1.500,00`, `1200` or the
/// plain `350.00` older screens send, in cents. `None` when it isn't money.
///
/// With a comma, dots group thousands and the comma marks the cents. Without
/// one, a dot groups thousands only when there are several or it is followed
/// by exactly three digits (`1.200`); otherwise it is the decimal point.
pub fn cents_from(input: &str) -> Option<i32> {
    let amount = input.trim();
    let amount = amount.strip_prefix("R$").map_or(amount, str::trim_start);

    let (whole, fraction) = match amount.split_once(',') {
        Some((whole, fraction)) => (grouped(whole)?, fraction),
        None => match amount.rsplit_once('.') {
            Some((_, tail)) if tail.len() == 3 => (grouped(amount)?, ""),
            Some((whole, fraction)) if !whole.contains('.') => (whole.to_string(), fraction),
            Some(_) => (grouped(amount)?, ""),
            None => (amount.to_string(), ""),
        },
    };

    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());

    if !digits(&whole) || fraction.len() > 2 || (!fraction.is_empty() && !digits(fraction)) {
        return None;
    }

    let cents = format!("{fraction:0<2}").parse::<i64>().ok()?;
    let total = whole.parse::<i64>().ok()?.checked_mul(100)?.checked_add(cents)?;

    i32::try_from(total).ok()
}

/// `1.234.567` without its dots, when every group after the first has three
/// digits.
fn grouped(whole: &str) -> Option<String> {
    let mut groups = whole.split('.');
    let first = groups.next()?;

    if whole.contains('.') && (first.is_empty() || first.len() > 3) {
        return None;
    }

    let rest: Vec<_> = groups.collect();

    rest.iter()
        .all(|group| group.len() == 3)
        .then(|| format!("{first}{}", rest.concat()))
}

/// Cents as the bare amount the money input shows: `1.500,00`.
pub fn input_from(cents: i32) -> String {
    brl(cents).trim_start_matches("R$ ").to_string()
}

#[cfg(test)]
mod tests {
    use super::{brl, cents_from, input_from};

    #[test]
    fn amounts_are_read_the_way_people_type_them() {
        assert_eq!(cents_from("1.500,00"), Some(150_000));
        assert_eq!(cents_from("R$ 1.500,5"), Some(150_050));
        assert_eq!(cents_from("1200"), Some(120_000));
        assert_eq!(cents_from("1.200"), Some(120_000));
        assert_eq!(cents_from("350.00"), Some(35_000));
        assert_eq!(cents_from("0,05"), Some(5));
        assert_eq!(cents_from("2.500.000,00"), Some(250_000_000));
    }

    #[test]
    fn anything_else_is_not_money() {
        for input in ["", "abc", "1,2,3", "1.50,00", "12,345", "1.2.3", "-5", "R$", "1.500.0"] {
            assert_eq!(cents_from(input), None, "{input:?}");
        }
    }

    #[test]
    fn cents_go_back_into_the_input() {
        assert_eq!(input_from(150_000), "1.500,00");
        assert_eq!(input_from(0), "0,00");
    }

    #[test]
    fn prices_read_as_reais() {
        assert_eq!(brl(0), "R$ 0,00");
        assert_eq!(brl(5), "R$ 0,05");
        assert_eq!(brl(45_000), "R$ 450,00");
        assert_eq!(brl(123_456_789), "R$ 1.234.567,89");
    }
}
