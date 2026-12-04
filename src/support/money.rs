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

#[cfg(test)]
mod tests {
    use super::brl;

    #[test]
    fn prices_read_as_reais() {
        assert_eq!(brl(0), "R$ 0,00");
        assert_eq!(brl(5), "R$ 0,05");
        assert_eq!(brl(45_000), "R$ 450,00");
        assert_eq!(brl(123_456_789), "R$ 1.234.567,89");
    }
}
