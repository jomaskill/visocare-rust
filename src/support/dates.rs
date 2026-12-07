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

/// `4 de agosto de 2026`, how the new-procedure wizard dates the expected
/// return.
pub fn spelled_out(date: civil::Date) -> String {
    let month = MONTHS[usize::try_from(date.month() - 1).unwrap_or_default()];

    format!("{} de {month} de {}", date.day(), date.year())
}

/// `4 de agosto`, how the patient list names the day a return is booked for.
pub fn day_and_month(date: civil::Date) -> String {
    let month = MONTHS[usize::try_from(date.month() - 1).unwrap_or_default()];

    format!("{} de {month}", date.day())
}

/// `13 set`, how the patient list dates a projected return.
pub fn short(date: civil::Date) -> String {
    let month = MONTHS[usize::try_from(date.month() - 1).unwrap_or_default()];

    format!("{} {}", date.day(), month.chars().take(3).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_written_out_in_portuguese() {
        assert_eq!(long(civil::date(2026, 3, 12)), "12 de março de 2026");
        assert_eq!(long(civil::date(2025, 12, 1)), "01 de dezembro de 2025");
        assert_eq!(spelled_out(civil::date(2026, 8, 4)), "4 de agosto de 2026");
        assert_eq!(day_and_month(civil::date(2026, 8, 4)), "4 de agosto");
        assert_eq!(short(civil::date(2026, 9, 5)), "5 set");
        assert_eq!(short(civil::date(2026, 3, 13)), "13 mar");
    }
}
