//! CPF as domain knowledge: normalization, check digits and display masking.
//!
//! The identity challenge on public signing links compares against this, so a
//! malformed CPF on file is not cosmetic — it is a field the second factor
//! cannot use...

const LENGTH: usize = 11;

pub fn digits_of(cpf: &str) -> String {
    cpf.chars().filter(char::is_ascii_digit).collect()
}

/// Whether the number has 11 digits and both check digits verify. The eleven
/// repeated-digit sequences satisfy the arithmetic but are never issued.
pub fn is_valid(cpf: &str) -> bool {
    let digits: Vec<u32> = digits_of(cpf).chars().filter_map(|digit| digit.to_digit(10)).collect();

    if digits.len() != LENGTH || digits.iter().all(|digit| *digit == digits[0]) {
        return false;
    }

    [9, 10]
        .into_iter()
        .all(|position| digits[position] == check_digit(&digits, position))
}

/// `000.000.000-00`, or the input untouched when it isn't a full number.
pub fn format(cpf: &str) -> String {
    let digits = digits_of(cpf);

    if digits.len() != LENGTH {
        return cpf.to_owned();
    }

    format!(
        "{}.{}.{}-{}",
        &digits[0..3],
        &digits[3..6],
        &digits[6..9],
        &digits[9..11]
    )
}

/// `123.***.***-00`: enough for a signer to recognise their own document on
/// the public verification page, not enough to identify them from it.
pub fn mask(cpf: &str) -> Option<String> {
    let digits = digits_of(cpf);

    if digits.len() != LENGTH {
        return (!cpf.is_empty()).then(|| "***".to_owned());
    }

    Some(format!("{}.***.***-{}", &digits[0..3], &digits[9..11]))
}

/// Weighted sum of the digits preceding `position`, mod 11.
fn check_digit(digits: &[u32], position: usize) -> u32 {
    let weight = position as u32 + 1;

    let sum: u32 = digits[..position]
        .iter()
        .enumerate()
        .map(|(index, digit)| digit * (weight - index as u32))
        .sum();

    match (sum * 10) % 11 {
        10 => 0,
        remainder => remainder,
    }
}
