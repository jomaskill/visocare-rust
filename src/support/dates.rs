use laravel::time::civil;

const MONTHS: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];

/// `12 de março de 2026`, how the clinical timeline dates a procedure.
pub fn long(date: civil::Date) -> String {
    let month = MONTHS[usize::try_from(date.month() - 1).unwrap_or_default()];

    format!("{:02} de {month} de {}", date.day(), date.year())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_written_out_in_portuguese() {
        assert_eq!(long(civil::date(2026, 3, 12)), "12 de março de 2026");
        assert_eq!(long(civil::date(2025, 12, 1)), "01 de dezembro de 2025");
    }
}
