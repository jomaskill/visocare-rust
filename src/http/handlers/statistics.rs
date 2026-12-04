use laravel::auth::Authenticated;
use laravel::db::{self, Condition};
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil;
use serde::Serialize;

use crate::models::{Patient, Procedure, User};
use crate::support::legal_time;
use crate::support::money::brl;

const MONTHS: [&str; 12] = [
    "Janeiro",
    "Fevereiro",
    "Março",
    "Abril",
    "Maio",
    "Junho",
    "Julho",
    "Agosto",
    "Setembro",
    "Outubro",
    "Novembro",
    "Dezembro",
];

#[laravel::query]
pub struct ReportFilters {
    pub ano: Option<i16>,
    #[default]
    pub com_valor: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Tally {
    label: String,
    count: usize,
    count_label: String,
    value: String,
}

impl Tally {
    fn new(label: impl Into<String>, prices: &[Option<i32>]) -> Self {
        let count = prices.len();

        Self {
            label: label.into(),
            count,
            count_label: if count == 1 {
                "1 procedimento".into()
            } else {
                format!("{count} procedimentos")
            },
            value: brl(prices.iter().flatten().sum()),
        }
    }
}

/// Procedures of archived patients stay out, as the PHP report's `whereHas`
/// skips soft-deleted patients.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<ReportFilters>,
) -> laravel::Result<Page> {
    head::merge(Head::new().title("Relatórios").hidden_from_robots());

    let current_year = laravel::now().in_tz(legal_time::TIMEZONE)?.year();

    let earliest: Option<civil::Date> = Procedure::query()
        .filter(owned_by(&user))
        .min(Procedure::procedure_date)
        .await?;
    let earliest_year = earliest.map_or(current_year, |date| date.year().min(current_year));

    let available_years: Vec<i16> = (earliest_year..=current_year).rev().collect();
    let year = filters
        .ano
        .filter(|year| available_years.contains(year))
        .unwrap_or(current_year);

    let procedures: Vec<(civil::Date, Option<i32>)> = db::table("procedures")
        .select((Procedure::procedure_date, Procedure::price))
        .filter(owned_by(&user))
        .filter(Procedure::procedure_date.ge(civil::date(year, 1, 1)))
        .filter(Procedure::procedure_date.lt(civil::date(year + 1, 1, 1)))
        .filter(filters.com_valor.then(|| Procedure::price.is_not_null()))
        .get()
        .await?;

    let months: Vec<Tally> = MONTHS
        .iter()
        .zip(1..)
        .map(|(label, month)| {
            let prices: Vec<_> = procedures
                .iter()
                .filter(|(date, _)| date.month() == month)
                .map(|(_, price)| *price)
                .collect();

            Tally::new(*label, &prices)
        })
        .collect();

    let prices: Vec<_> = procedures.iter().map(|(_, price)| *price).collect();

    Ok(inertia::render(
        "statistics/Index",
        props! {
            year,
            onlyWithPrice => filters.com_valor,
            availableYears => available_years,
            total => Tally::new(year.to_string(), &prices),
            months,
        },
    ))
}

fn owned_by(user: &User) -> Condition {
    Procedure::patient_id.is_in(
        Patient::query()
            .filter(Patient::for_user(user))
            .select_column(Patient::id),
    )
}
