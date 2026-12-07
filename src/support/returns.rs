//! When patients are due back, ported from the PHP app's `ReturnIntervals`
//! and `ReturnProjection`. A return is projected from the newest procedure a
//! patient had in each tracked category; logging a `ProcedureReturn` never
//! moves it.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use laravel::prelude::*;
use laravel::time::civil;

use crate::models::{Patient, Procedure, ProcedureCategory, ReturnIntervalUnit, User, UserReturnInterval};
use crate::support::dates;

/// One category's interval, stored or built in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReturnIntervalSetting {
    pub category: ProcedureCategory,
    pub tracked: bool,
    pub amount: Option<i16>,
    pub unit: ReturnIntervalUnit,
}

impl ReturnIntervalSetting {
    /// The category's usual lifespan in months; `Outro` has none, so it is
    /// off until the professional sets one.
    pub fn default_for(category: ProcedureCategory) -> Self {
        let months = category.lifespan_months();

        Self {
            category,
            tracked: months.is_some(),
            amount: months.map(i16::from),
            unit: ReturnIntervalUnit::Months,
        }
    }

    /// Off, or on with an amount the unit allows.
    pub fn is_valid(&self) -> bool {
        !self.tracked
            || self
                .amount
                .is_some_and(|amount| (1..=self.unit.max_amount()).contains(&amount))
    }

    pub fn is_default(&self) -> bool {
        let default = Self::default_for(self.category);

        if !default.tracked {
            return !self.tracked;
        }

        self.tracked && self.unit == ReturnIntervalUnit::Months && self.amount == default.amount
    }

    fn projects(&self) -> bool {
        self.tracked && self.is_valid()
    }

    /// Months overflow the way Carbon's `addMonths` does, so the 31st plus
    /// one month in a 30-day month lands on the 1st after it, matching the
    /// PHP app and its SQL.
    fn expected_return(&self, performed_on: civil::Date) -> Option<civil::Date> {
        if !self.projects() {
            return None;
        }

        let amount = i64::from(self.amount?);

        match self.unit {
            ReturnIntervalUnit::Weeks => performed_on.checked_add((amount * 7).days()).ok(),
            ReturnIntervalUnit::Months => performed_on
                .first_of_month()
                .checked_add(amount.months())
                .and_then(|month| month.checked_add(i64::from(performed_on.day() - 1).days()))
                .ok(),
        }
    }
}

/// Every category's interval for one professional.
#[derive(Clone, Debug)]
pub struct ReturnIntervals {
    pub user_id: i64,
    settings: Vec<ReturnIntervalSetting>,
}

impl ReturnIntervals {
    pub async fn for_user(user_id: i64) -> laravel::Result<Self> {
        let stored = UserReturnInterval::query()
            .filter(UserReturnInterval::user_id.eq(user_id))
            .get()
            .await?;

        let settings = ProcedureCategory::ALL
            .into_iter()
            .map(|category| match stored.iter().find(|row| row.category == category) {
                Some(row) => ReturnIntervalSetting {
                    category,
                    tracked: row.tracked,
                    amount: row.amount,
                    unit: row.unit,
                },
                None => ReturnIntervalSetting::default_for(category),
            })
            .collect();

        Ok(Self { user_id, settings })
    }

    /// A draft with some categories replaced, for previewing a change before
    /// it is saved.
    pub fn with_settings(&self, changes: &[ReturnIntervalSetting]) -> Self {
        let settings = self
            .settings
            .iter()
            .map(|setting| {
                changes
                    .iter()
                    .find(|change| change.category == setting.category)
                    .copied()
                    .unwrap_or(*setting)
            })
            .collect();

        Self {
            user_id: self.user_id,
            settings,
        }
    }

    pub fn setting(&self, category: ProcedureCategory) -> ReturnIntervalSetting {
        self.settings
            .iter()
            .find(|setting| setting.category == category)
            .copied()
            .unwrap_or_else(|| ReturnIntervalSetting::default_for(category))
    }

    pub fn is_tracked(&self, category: ProcedureCategory) -> bool {
        self.setting(category).projects()
    }

    pub fn tracked(&self) -> Vec<ReturnIntervalSetting> {
        self.settings
            .iter()
            .filter(|setting| setting.projects())
            .copied()
            .collect()
    }

    pub fn tracked_categories(&self) -> Vec<ProcedureCategory> {
        self.tracked().into_iter().map(|setting| setting.category).collect()
    }

    pub fn expected_return(&self, category: ProcedureCategory, performed_on: civil::Date) -> Option<civil::Date> {
        self.setting(category).expected_return(performed_on)
    }
}

/// A patient due back for one category.
#[derive(Clone, Debug, PartialEq)]
pub struct ReturnProjection {
    pub patient_id: i64,
    pub patient_name: String,
    pub category: ProcedureCategory,
    pub expected_return: civil::Date,
}

/// The patient list's return badge.
#[derive(Clone, Debug, PartialEq)]
pub struct ReturnLabel {
    /// `13 set`.
    pub label: String,
    pub overdue: bool,
    /// Days in arrears, when overdue.
    pub days: Option<i32>,
    /// Further categories that are also overdue.
    pub extra: usize,
}

impl ReturnProjection {
    /// The professional's returns falling between both dates, inclusive,
    /// soonest first. Archived patients are left out.
    pub async fn in_range(user: &User, from: civil::Date, to: civil::Date) -> laravel::Result<Vec<Self>> {
        let intervals = ReturnIntervals::for_user(user.id).await?;
        let categories = intervals.tracked_categories();

        if categories.is_empty() {
            return Ok(Vec::new());
        }

        let names: HashMap<i64, String> = Patient::query()
            .filter(Patient::for_user(user))
            .get()
            .await?
            .into_iter()
            .map(|patient| (patient.id, patient.name))
            .collect();

        let procedures = Procedure::query()
            .filter(Procedure::patient_id.is_in(names.keys().copied()))
            .filter(Procedure::category.is_in(categories))
            .get()
            .await?;

        let mut projections: Vec<_> = project(&procedures, &intervals, |patient_id| {
            names.get(&patient_id).cloned().unwrap_or_default()
        })
        .into_iter()
        .filter(|projection| (from..=to).contains(&projection.expected_return))
        .collect();

        projections.sort_by(|a, b| {
            a.expected_return
                .cmp(&b.expected_return)
                .then(a.patient_id.cmp(&b.patient_id))
        });

        Ok(projections)
    }

    /// One return per category the patient was treated in, soonest first.
    /// Pass the professional's intervals when they are already loaded.
    pub async fn for_patient(patient: &Patient, intervals: Option<&ReturnIntervals>) -> laravel::Result<Vec<Self>> {
        let owner = patient.user_id.unwrap_or_default();
        let loaded;
        let intervals = match intervals {
            Some(intervals) => intervals,
            None => {
                loaded = ReturnIntervals::for_user(owner).await?;
                &loaded
            }
        };

        if intervals.user_id != owner {
            return Err(laravel::Error::msg(
                "the return intervals belong to another professional",
            ));
        }

        let procedures = patient.procedures().get().await?;
        let mut projections = project(&procedures, intervals, |_| patient.name.clone());

        projections.sort_by(by_date_then_category);

        Ok(projections)
    }

    /// Every listed patient's returns at once, soonest first, keyed by
    /// patient. The patients must be the intervals' professional's.
    pub async fn for_patients(
        patient_ids: &[i64],
        intervals: &ReturnIntervals,
    ) -> laravel::Result<HashMap<i64, Vec<Self>>> {
        let patients = Patient::query()
            .filter(Patient::user_id.eq(intervals.user_id))
            .filter(Patient::id.is_in(patient_ids.iter().copied()))
            .select_column(Patient::id);

        let procedures = Procedure::query()
            .filter(Procedure::patient_id.is_in(patients))
            .get()
            .await?;

        let mut grouped: HashMap<i64, Vec<Self>> = HashMap::new();

        for projection in project(&procedures, intervals, |_| String::new()) {
            grouped.entry(projection.patient_id).or_default().push(projection);
        }

        for projections in grouped.values_mut() {
            projections.sort_by(by_date_then_category);
        }

        Ok(grouped)
    }

    /// The return the patient list shows: the most overdue one, or else the
    /// next one coming up.
    pub fn primary(projections: &[Self], today: civil::Date) -> Option<&Self> {
        let mut ordered: Vec<&Self> = projections.iter().collect();
        ordered.sort_by(|a, b| by_date_then_category(a, b));

        ordered
            .iter()
            .find(|projection| projection.is_overdue(today))
            .or_else(|| ordered.first())
            .copied()
    }

    pub fn label_for(projections: &[Self], today: civil::Date) -> Option<ReturnLabel> {
        let chosen = Self::primary(projections, today)?;
        let overdue = projections
            .iter()
            .filter(|projection| projection.is_overdue(today))
            .count();

        Some(ReturnLabel {
            label: dates::short(chosen.expected_return),
            overdue: overdue > 0,
            days: (overdue > 0).then(|| (today - chosen.expected_return).get_days().abs()),
            extra: overdue.saturating_sub(1),
        })
    }

    /// Due today already counts.
    pub fn is_overdue(&self, today: civil::Date) -> bool {
        self.expected_return <= today
    }
}

/// How many patients a change of intervals would move onto or off the
/// overdue list, shown before the change is saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReturnIntervalImpact {
    pub entering: usize,
    pub leaving: usize,
}

impl ReturnIntervalImpact {
    /// Compares the saved intervals with the same ones after `changes`.
    /// Archived patients and patients already booked from `today` on are
    /// left out, since neither needs a nudge to come back.
    pub async fn preview(user: &User, changes: &[ReturnIntervalSetting], today: civil::Date) -> laravel::Result<Self> {
        let saved = ReturnIntervals::for_user(user.id).await?;
        let draft = saved.with_settings(changes);
        let procedures = unbooked_procedures(user, today).await?;

        let before = overdue_patients(&procedures, &saved, today);
        let after = overdue_patients(&procedures, &draft, today);

        Ok(Self {
            entering: after.difference(&before).count(),
            leaving: before.difference(&after).count(),
        })
    }

    pub fn moves_anyone(&self) -> bool {
        self.entering + self.leaving > 0
    }
}

/// How many of the professional's patients are past a return with nothing
/// booked from `today` on: the dashboard's "Retornos em atraso".
pub async fn overdue_patient_count(user: &User, today: civil::Date) -> laravel::Result<usize> {
    Ok(overdue_patient_ids(user, today).await?.len())
}

/// The patients `overdue_patient_count` counts, most overdue first: ordered
/// by each one's earliest projected return, then by id, as the patient
/// list's "Retorno em atraso" pages through them.
pub async fn overdue_patient_ids(user: &User, today: civil::Date) -> laravel::Result<Vec<i64>> {
    let intervals = ReturnIntervals::for_user(user.id).await?;
    let procedures = unbooked_procedures(user, today).await?;
    let mut earliest: HashMap<i64, civil::Date> = HashMap::new();

    for projection in project(&procedures, &intervals, |_| String::new()) {
        earliest
            .entry(projection.patient_id)
            .and_modify(|soonest| *soonest = (*soonest).min(projection.expected_return))
            .or_insert(projection.expected_return);
    }

    let mut overdue: Vec<(civil::Date, i64)> = earliest
        .into_iter()
        .filter(|(_, soonest)| *soonest <= today)
        .map(|(patient_id, soonest)| (soonest, patient_id))
        .collect();

    overdue.sort_unstable();

    Ok(overdue.into_iter().map(|(_, patient_id)| patient_id).collect())
}

/// The procedures of the professional's active patients that have nothing
/// booked from `today` on.
async fn unbooked_procedures(user: &User, today: civil::Date) -> laravel::Result<Vec<Procedure>> {
    let patients = Patient::query()
        .filter(Patient::for_user(user))
        .filter(Patient::without_upcoming_appointment(user, today))
        .select_column(Patient::id);

    Procedure::query()
        .filter(Procedure::patient_id.is_in(patients))
        .get()
        .await
}

fn overdue_patients(procedures: &[Procedure], intervals: &ReturnIntervals, today: civil::Date) -> HashSet<i64> {
    project(procedures, intervals, |_| String::new())
        .into_iter()
        .filter(|projection| projection.is_overdue(today))
        .map(|projection| projection.patient_id)
        .collect()
}

fn by_date_then_category(a: &ReturnProjection, b: &ReturnProjection) -> Ordering {
    a.expected_return
        .cmp(&b.expected_return)
        .then_with(|| a.category.value().cmp(b.category.value()))
}

/// Keeps the newest procedure per patient and category (the higher id on the
/// same day) and projects its return.
fn project(
    procedures: &[Procedure],
    intervals: &ReturnIntervals,
    name_of: impl Fn(i64) -> String,
) -> Vec<ReturnProjection> {
    let mut latest: Vec<&Procedure> = Vec::new();

    for procedure in procedures
        .iter()
        .filter(|procedure| intervals.is_tracked(procedure.category))
    {
        match latest
            .iter_mut()
            .find(|kept| kept.patient_id == procedure.patient_id && kept.category == procedure.category)
        {
            Some(kept) if supersedes(procedure, kept) => *kept = procedure,
            Some(_) => {}
            None => latest.push(procedure),
        }
    }

    latest
        .into_iter()
        .filter_map(|procedure| {
            Some(ReturnProjection {
                expected_return: intervals.expected_return(procedure.category, procedure.procedure_date)?,
                patient_id: procedure.patient_id,
                patient_name: name_of(procedure.patient_id),
                category: procedure.category,
            })
        })
        .collect()
}

fn supersedes(candidate: &Procedure, incumbent: &Procedure) -> bool {
    (candidate.procedure_date, candidate.id) > (incumbent.procedure_date, incumbent.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setting(unit: ReturnIntervalUnit, amount: i16) -> ReturnIntervalSetting {
        ReturnIntervalSetting {
            category: ProcedureCategory::BotulinumToxin,
            tracked: true,
            amount: Some(amount),
            unit,
        }
    }

    fn due(unit: ReturnIntervalUnit, amount: i16, performed_on: civil::Date) -> Option<civil::Date> {
        setting(unit, amount).expected_return(performed_on)
    }

    #[test]
    fn months_overflow_past_the_end_of_a_short_month() {
        use ReturnIntervalUnit::Months;

        assert_eq!(due(Months, 1, civil::date(2026, 1, 31)), Some(civil::date(2026, 3, 3)));
        assert_eq!(due(Months, 12, civil::date(2028, 2, 29)), Some(civil::date(2029, 3, 1)));
        assert_eq!(due(Months, 1, civil::date(2026, 5, 31)), Some(civil::date(2026, 7, 1)));
        assert_eq!(due(Months, 4, civil::date(2026, 5, 13)), Some(civil::date(2026, 9, 13)));
    }

    #[test]
    fn weeks_add_seven_days_each() {
        use ReturnIntervalUnit::Weeks;

        assert_eq!(due(Weeks, 1, civil::date(2026, 2, 22)), Some(civil::date(2026, 3, 1)));
        assert_eq!(
            due(Weeks, 52, civil::date(2027, 12, 31)),
            Some(civil::date(2028, 12, 29))
        );
    }

    #[test]
    fn an_amount_out_of_range_projects_nothing() {
        assert!(!setting(ReturnIntervalUnit::Weeks, 53).is_valid());
        assert!(!setting(ReturnIntervalUnit::Months, 0).is_valid());
        assert_eq!(due(ReturnIntervalUnit::Months, 37, civil::date(2026, 1, 1)), None);
    }

    #[test]
    fn defaults_follow_each_categorys_lifespan() {
        let toxin = ReturnIntervalSetting::default_for(ProcedureCategory::BotulinumToxin);
        let other = ReturnIntervalSetting::default_for(ProcedureCategory::Other);

        assert_eq!((toxin.tracked, toxin.amount), (true, Some(4)));
        assert_eq!((other.tracked, other.amount), (false, None));
        assert!(toxin.is_default() && other.is_default());
        assert!(!setting(ReturnIntervalUnit::Weeks, 4).is_default());
    }
}
