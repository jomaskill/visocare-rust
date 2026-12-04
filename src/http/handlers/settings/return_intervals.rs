use std::collections::BTreeMap;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::models::{ProcedureCategory, ReturnIntervalUnit, User, UserReturnInterval};
use crate::support::legal_time;
use crate::support::returns::{ReturnIntervalImpact, ReturnIntervalSetting, ReturnIntervals};

/// Every category's interval as the catalogue page edits it, keyed by the
/// category's stored value.
#[laravel::input]
#[validate(authenticated)]
pub struct ReturnIntervalsDraft {
    pub intervals: BTreeMap<String, IntervalRow>,
    /// Set once the professional has seen how many patients the change moves.
    #[serde(default)]
    pub confirmed: bool,
}

#[laravel::input]
pub struct IntervalRow {
    #[serde(default)]
    pub off: bool,
    pub amount: Option<String>,
    #[serde(default)]
    pub unit: ReturnIntervalUnit,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntervalField {
    category: ProcedureCategory,
    label: &'static str,
    off: bool,
    amount: String,
    unit: ReturnIntervalUnit,
    default_amount: Option<i16>,
}

/// The form the catalogue page starts from.
pub async fn fields_for(user: &User) -> laravel::Result<Vec<IntervalField>> {
    let intervals = ReturnIntervals::for_user(user.id).await?;

    Ok(ProcedureCategory::ALL
        .into_iter()
        .map(|category| {
            let setting = intervals.setting(category);

            IntervalField {
                category,
                label: category.label(),
                off: !setting.tracked,
                amount: setting.amount.map(|amount| amount.to_string()).unwrap_or_default(),
                unit: setting.unit,
                default_amount: ReturnIntervalSetting::default_for(category).amount,
            }
        })
        .collect())
}

/// Saves the intervals, unless they would move patients onto or off the
/// overdue list and the professional has not confirmed that yet.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(draft): Valid<ReturnIntervalsDraft>,
) -> laravel::Result<Redirect> {
    let settings = settings_from(&draft)?;

    if !draft.confirmed {
        let today = laravel::now().in_tz(legal_time::TIMEZONE)?.date();
        let impact = ReturnIntervalImpact::preview(&user, &settings, today).await?;

        if impact.moves_anyone() {
            inertia::flash("intervalImpact", impact_sentence(impact))?;

            return Ok(Redirect::back());
        }
    }

    save(&user, &settings).await?;

    inertia::flash("toast", "Intervalos de retorno salvos.")?;

    Ok(Redirect::back())
}

fn settings_from(draft: &ReturnIntervalsDraft) -> laravel::Result<Vec<ReturnIntervalSetting>> {
    let mut errors = InvalidInput::new();
    let mut settings = Vec::new();

    for category in ProcedureCategory::ALL {
        let Some(row) = draft.intervals.get(category.value()) else {
            continue;
        };

        let amount = row
            .amount
            .as_deref()
            .and_then(|amount| amount.trim().parse::<i16>().ok());
        let setting = ReturnIntervalSetting {
            category,
            tracked: !row.off,
            amount,
            unit: row.unit,
        };

        if !setting.is_valid() {
            errors.add(
                format!("intervals.{}.amount", category.value()),
                format!(
                    "Informe um número inteiro de 1 a {} {}.",
                    row.unit.max_amount(),
                    row.unit.label()
                ),
            );
        }

        settings.push(setting);
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(settings)
}

/// A setting equal to the built-in default keeps no row, so a later change
/// to the default reaches it.
async fn save(user: &User, settings: &[ReturnIntervalSetting]) -> laravel::Result<()> {
    db::transaction(async |_| {
        for setting in settings {
            let row = UserReturnInterval::user_id.eq(user.id) & UserReturnInterval::category.eq(setting.category);

            if setting.is_default() {
                UserReturnInterval::query().filter(row).delete().await?;

                continue;
            }

            let amount = setting
                .amount
                .filter(|amount| (1..=setting.unit.max_amount()).contains(amount));

            UserReturnInterval::update_or_create(
                row,
                create!(UserReturnInterval {
                    tracked: setting.tracked,
                    amount: amount,
                    unit: setting.unit,
                    ..
                }),
            )
            .await?;
        }

        Ok(())
    })
    .await
}

fn impact_sentence(impact: ReturnIntervalImpact) -> String {
    let ReturnIntervalImpact { entering, leaving } = impact;
    let mut parts = Vec::new();

    match entering {
        0 => {}
        1 => parts.push("1 paciente passa a ter retorno em atraso".to_owned()),
        _ => parts.push(format!("{entering} pacientes passam a ter retorno em atraso")),
    }

    match (leaving, entering > 0) {
        (0, _) => {}
        (1, true) => parts.push("1 deixa de ter".to_owned()),
        (_, true) => parts.push(format!("{leaving} deixam de ter")),
        (1, false) => parts.push("1 paciente deixa de ter retorno em atraso".to_owned()),
        (_, false) => parts.push(format!("{leaving} pacientes deixam de ter retorno em atraso")),
    }

    parts.join(" · ")
}
