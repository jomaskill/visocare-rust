//! The agenda's calendar math, ported from the PHP app's `CalendarPeriod`,
//! `WeekTimeGrid` and `AgendaTime`. Every date here is a Brasília wall-clock
//! date: Brazil has had no daylight saving since 2019, so a day is always
//! 1440 minutes long.

use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan, civil};
use serde::{Deserialize, Serialize};

use crate::support::legal_time::TIMEZONE;

pub const MINUTES_PER_DAY: i32 = 1440;
pub const MINIMUM_BLOCK_MINUTES: i32 = 30;
pub const WORKDAY_START_MINUTE: i32 = 420;
pub const WORKDAY_END_MINUTE: i32 = 1260;
pub const VISIBLE_MINUTES: i32 = 840;

const WEEKDAYS: [&str; 7] = ["Domingo", "Segunda", "Terça", "Quarta", "Quinta", "Sexta", "Sábado"];
const FULL_WEEKDAYS: [&str; 7] = [
    "domingo",
    "segunda-feira",
    "terça-feira",
    "quarta-feira",
    "quinta-feira",
    "sexta-feira",
    "sábado",
];
const SHORT_WEEKDAYS: [&str; 7] = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];
const SHORT_MONTHS: [&str; 12] = [
    "jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez",
];

/// Today on the professional's wall clock.
pub fn today() -> laravel::Result<civil::Date> {
    Ok(laravel::now().in_tz(TIMEZONE)?.date())
}

/// `14:30`, the Brasília time an instant falls at.
pub fn local_time(instant: Timestamp) -> laravel::Result<civil::Time> {
    Ok(instant.in_tz(TIMEZONE)?.time())
}

pub fn minute_of_day(time: civil::Time) -> i32 {
    i32::from(time.hour()) * 60 + i32::from(time.minute())
}

/// `Amanhã, 17/09` or `Quarta, 16/09`, how the day detail is headed.
pub fn day_heading(day: civil::Date, today: civil::Date) -> String {
    let date = format!("{:02}/{:02}", day.day(), day.month());

    if day == plus_days(today, 1) {
        return format!("Amanhã, {date}");
    }

    format!("{}, {date}", WEEKDAYS[weekday(day)])
}

/// `sexta-feira`, as people name the day.
pub fn weekday_name(day: civil::Date) -> &'static str {
    FULL_WEEKDAYS[weekday(day)]
}

/// `dom`, `seg`… as the calendar's day headers abbreviate them.
pub fn short_weekday(day: civil::Date) -> &'static str {
    SHORT_WEEKDAYS[weekday(day)]
}

pub fn is_weekend(day: civil::Date) -> bool {
    matches!(weekday(day), 0 | 6)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
pub enum CalendarView {
    #[default]
    #[serde(rename = "week")]
    Week,
    #[serde(rename = "next_30_days")]
    NextThirtyDays,
}

impl CalendarView {
    /// How many periods the arrows may step away from the current one.
    fn max_offset(self) -> i32 {
        match self {
            Self::Week => 52,
            Self::NextThirtyDays => 12,
        }
    }

    pub fn clamp_offset(self, offset: i32) -> i32 {
        offset.clamp(-self.max_offset(), self.max_offset())
    }
}

/// The days a calendar view shows: a Sunday-to-Saturday week, or 30 days
/// from today, laid out on whole Sunday-start weeks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarPeriod {
    pub view: CalendarView,
    pub offset: i32,
    pub start: civil::Date,
    pub end: civil::Date,
    pub grid_start: civil::Date,
    pub week_count: usize,
}

impl CalendarPeriod {
    pub fn resolve(view: CalendarView, offset: i32, today: civil::Date) -> Self {
        let offset = view.clamp_offset(offset);

        let (start, end) = match view {
            CalendarView::NextThirtyDays => {
                let start = plus_days(today, 30 * i64::from(offset));
                (start, plus_days(start, 29))
            }
            CalendarView::Week => {
                let start = plus_days(start_of_week(today), 7 * i64::from(offset));
                (start, plus_days(start, 6))
            }
        };

        let grid_start = start_of_week(start);
        let week_count = (0..).take_while(|week| plus_days(grid_start, 7 * week) <= end).count();

        Self {
            view,
            offset,
            start,
            end,
            grid_start,
            week_count,
        }
    }

    pub fn contains(&self, day: civil::Date) -> bool {
        (self.start..=self.end).contains(&day)
    }

    /// Every day of the grid, week by week, including the days before and
    /// after the period that fill out its first and last weeks.
    pub fn weeks(&self) -> Vec<[civil::Date; 7]> {
        (0..self.week_count)
            .map(|week| {
                let sunday = plus_days(self.grid_start, 7 * week as i64);
                std::array::from_fn(|day| plus_days(sunday, day as i64))
            })
            .collect()
    }

    /// `13 – 19 set`, `30 ago – 5 set`, `27 dez 2026 – 2 jan 2027`; the year
    /// shows only when the period leaves the current one.
    pub fn label(&self, today: civil::Date) -> String {
        let (start, end) = (self.start, self.end);

        if start.year() != end.year() {
            return format!(
                "{} {} {} – {} {} {}",
                start.day(),
                short_month(start),
                start.year(),
                end.day(),
                short_month(end),
                end.year()
            );
        }

        let base = if start.month() == end.month() {
            format!("{} – {} {}", start.day(), end.day(), short_month(end))
        } else {
            format!(
                "{} {} – {} {}",
                start.day(),
                short_month(start),
                end.day(),
                short_month(end)
            )
        };

        if start.year() == today.year() {
            base
        } else {
            format!("{base} {}", start.year())
        }
    }
}

/// A timed entry to place on a day's column.
#[derive(Clone, Debug)]
pub struct TimedItem<K> {
    pub key: K,
    pub start_minute: i32,
    pub duration_minutes: i32,
}

/// Where a block sits in its day column, in minutes from midnight, and
/// which of the side-by-side columns its overlap cluster gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Placement {
    pub top: i32,
    pub height: i32,
    pub column: usize,
    pub columns: usize,
}

/// Lays out a day's timed entries. Blocks shorter than 30 minutes are
/// drawn at 30 so they stay tappable, nothing runs past midnight, and
/// overlapping blocks split the column among themselves.
pub fn layout<K: Clone + Ord>(items: &[TimedItem<K>]) -> Vec<(K, Placement)> {
    let mut prepared: Vec<(K, i32, i32)> = items
        .iter()
        .map(|item| {
            let top = item.start_minute.clamp(0, MINUTES_PER_DAY - 1);
            let height = item
                .duration_minutes
                .max(MINIMUM_BLOCK_MINUTES)
                .min(MINUTES_PER_DAY - top);

            (item.key.clone(), top, height)
        })
        .collect();

    prepared.sort_by(|a, b| (a.1, -a.2, &a.0).cmp(&(b.1, -b.2, &b.0)));

    let mut placements = Vec::with_capacity(prepared.len());
    let mut cluster: Vec<(K, i32, i32, usize)> = Vec::new();
    let mut column_ends: Vec<i32> = Vec::new();
    let mut cluster_end: Option<i32> = None;

    for (key, top, height) in prepared {
        if cluster_end.is_some_and(|end| top >= end) {
            place(&mut placements, std::mem::take(&mut cluster));
            column_ends.clear();
        }

        let end = top + height;
        let column = match column_ends.iter().position(|column_end| *column_end <= top) {
            Some(column) => {
                column_ends[column] = end;
                column
            }
            None => {
                column_ends.push(end);
                column_ends.len() - 1
            }
        };

        cluster.push((key, top, height, column));
        cluster_end = Some(cluster_end.map_or(end, |cluster_end| cluster_end.max(end)));
    }

    place(&mut placements, cluster);

    placements
}

fn place<K>(placements: &mut Vec<(K, Placement)>, cluster: Vec<(K, i32, i32, usize)>) {
    let columns = cluster.iter().map(|member| member.3 + 1).max().unwrap_or(0);

    placements.extend(cluster.into_iter().map(|(key, top, height, column)| {
        (
            key,
            Placement {
                top,
                height,
                column,
                columns,
            },
        )
    }));
}

/// The minute the week grid opens scrolled to: the start of the working
/// day, unless it is late at night or early in the morning, when it opens
/// an hour before now.
pub fn initial_scroll_minute(now_minute: Option<i32>) -> i32 {
    let Some(now) = now_minute else {
        return WORKDAY_START_MINUTE;
    };

    if (WORKDAY_START_MINUTE..WORKDAY_END_MINUTE).contains(&now) {
        return WORKDAY_START_MINUTE;
    }

    (now / 60 * 60 - 60).clamp(0, MINUTES_PER_DAY - VISIBLE_MINUTES)
}

fn weekday(day: civil::Date) -> usize {
    day.weekday().to_sunday_zero_offset().unsigned_abs().into()
}

fn short_month(day: civil::Date) -> &'static str {
    SHORT_MONTHS[usize::from(day.month().unsigned_abs()) - 1]
}

fn start_of_week(day: civil::Date) -> civil::Date {
    plus_days(day, -(weekday(day) as i64))
}

fn plus_days(day: civil::Date, days: i64) -> civil::Date {
    day.saturating_add(days.days())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEPTEMBER_16: civil::Date = civil::date(2026, 9, 16);

    fn week(offset: i32) -> CalendarPeriod {
        CalendarPeriod::resolve(CalendarView::Week, offset, SEPTEMBER_16)
    }

    fn thirty_days(offset: i32) -> CalendarPeriod {
        CalendarPeriod::resolve(CalendarView::NextThirtyDays, offset, SEPTEMBER_16)
    }

    fn item(key: &'static str, start_minute: i32, duration_minutes: i32) -> TimedItem<&'static str> {
        TimedItem {
            key,
            start_minute,
            duration_minutes,
        }
    }

    /// Top, height, column and column count.
    type Spot = (i32, i32, usize, usize);

    fn placed(items: &[TimedItem<&'static str>]) -> Vec<(&'static str, Spot)> {
        let mut placements: Vec<_> = layout(items)
            .into_iter()
            .map(|(key, p)| (key, (p.top, p.height, p.column, p.columns)))
            .collect();
        placements.sort();
        placements
    }

    #[test]
    fn the_current_week_runs_sunday_to_saturday() {
        let period = week(0);

        assert_eq!(period.start, civil::date(2026, 9, 13));
        assert_eq!(period.end, civil::date(2026, 9, 19));
        assert_eq!(period.grid_start, civil::date(2026, 9, 13));
        assert_eq!(period.week_count, 1);
        assert_eq!(period.label(SEPTEMBER_16), "13 – 19 set");

        for today in [civil::date(2026, 9, 13), civil::date(2026, 9, 19)] {
            let period = CalendarPeriod::resolve(CalendarView::Week, 0, today);
            assert_eq!(period.start, civil::date(2026, 9, 13));
        }
    }

    #[test]
    fn week_offsets_step_a_week_at_a_time() {
        assert_eq!(week(1).start, civil::date(2026, 9, 20));
        assert_eq!(week(1).end, civil::date(2026, 9, 26));
        assert_eq!(week(1).label(SEPTEMBER_16), "20 – 26 set");
        assert_eq!(week(-2).start, civil::date(2026, 8, 30));
        assert_eq!(week(-2).label(SEPTEMBER_16), "30 ago – 5 set");
    }

    #[test]
    fn the_year_shows_only_outside_the_current_one() {
        assert_eq!(week(15).start, civil::date(2026, 12, 27));
        assert_eq!(week(15).label(SEPTEMBER_16), "27 dez 2026 – 2 jan 2027");
        assert_eq!(week(16).start, civil::date(2027, 1, 3));
        assert_eq!(week(16).label(SEPTEMBER_16), "3 – 9 jan 2027");
        assert_eq!(thirty_days(3).label(SEPTEMBER_16), "15 dez 2026 – 13 jan 2027");
        assert_eq!(thirty_days(4).label(SEPTEMBER_16), "14 jan – 12 fev 2027");
    }

    #[test]
    fn thirty_day_windows_tile_without_gaps() {
        let period = thirty_days(0);

        assert_eq!(period.start, SEPTEMBER_16);
        assert_eq!(period.end, civil::date(2026, 10, 15));
        assert_eq!(period.grid_start, civil::date(2026, 9, 13));
        assert_eq!(period.week_count, 5);
        assert_eq!(period.label(SEPTEMBER_16), "16 set – 15 out");

        assert_eq!(thirty_days(1).start, civil::date(2026, 10, 16));
        assert_eq!(thirty_days(1).end, civil::date(2026, 11, 14));
        assert_eq!(thirty_days(-1).start, civil::date(2026, 8, 17));
        assert_eq!(thirty_days(-1).end, civil::date(2026, 9, 15));
    }

    #[test]
    fn the_grid_fills_whole_sunday_start_weeks() {
        let weeks = thirty_days(0).weeks();

        assert_eq!(weeks.len(), 5);
        assert_eq!(weeks[0][0], civil::date(2026, 9, 13));
        assert_eq!(weeks[4][6], civil::date(2026, 10, 17));
        assert!(!thirty_days(0).contains(civil::date(2026, 9, 15)));
        assert!(thirty_days(0).contains(civil::date(2026, 10, 15)));
    }

    #[test]
    fn offsets_are_clamped_per_view() {
        assert_eq!(CalendarView::Week.clamp_offset(53), 52);
        assert_eq!(CalendarView::Week.clamp_offset(-99), -52);
        assert_eq!(CalendarView::NextThirtyDays.clamp_offset(13), 12);
        assert_eq!(CalendarView::NextThirtyDays.clamp_offset(-13), -12);

        let period = week(1000);
        assert_eq!(period.offset, 52);
        assert_eq!(period.start, civil::date(2027, 9, 12));
    }

    #[test]
    fn days_are_named_in_portuguese() {
        assert_eq!(short_weekday(civil::date(2026, 9, 13)), "dom");
        assert_eq!(short_weekday(civil::date(2026, 9, 19)), "sáb");
        assert_eq!(weekday_name(civil::date(2026, 9, 18)), "sexta-feira");
        assert!(is_weekend(civil::date(2026, 9, 19)));
        assert!(!is_weekend(SEPTEMBER_16));
        assert_eq!(day_heading(civil::date(2026, 9, 17), SEPTEMBER_16), "Amanhã, 17/09");
        assert_eq!(day_heading(SEPTEMBER_16, SEPTEMBER_16), "Quarta, 16/09");
    }

    #[test]
    fn brasilia_time_has_no_daylight_saving() -> laravel::Result<()> {
        let summer: Timestamp = "2026-01-10T13:30:00Z".parse()?;
        let winter: Timestamp = "2026-07-10T13:30:00Z".parse()?;

        assert_eq!(minute_of_day(local_time(summer)?), 630);
        assert_eq!(minute_of_day(local_time(winter)?), 630);
        assert_eq!(minute_of_day(civil::time(23, 45, 0, 0)), 1425);

        Ok(())
    }

    #[test]
    fn a_lone_block_fills_its_column() {
        assert!(layout::<&str>(&[]).is_empty());
        assert_eq!(placed(&[item("a", 840, 60)]), [("a", (840, 60, 0, 1))]);
    }

    #[test]
    fn overlapping_blocks_share_the_column() {
        assert_eq!(
            placed(&[item("a", 840, 60), item("b", 870, 60)]),
            [("a", (840, 60, 0, 2)), ("b", (870, 60, 1, 2))]
        );
        assert_eq!(
            placed(&[item("a", 840, 60), item("b", 900, 60)]),
            [("a", (840, 60, 0, 1)), ("b", (900, 60, 0, 1))]
        );
        assert_eq!(
            placed(&[item("a", 540, 120), item("b", 570, 30), item("c", 600, 30)]),
            [("a", (540, 120, 0, 2)), ("b", (570, 30, 1, 2)), ("c", (600, 30, 1, 2))]
        );
    }

    #[test]
    fn short_blocks_are_drawn_at_thirty_minutes() {
        assert_eq!(
            placed(&[item("a", 600, 15), item("b", 615, 15)]),
            [("a", (600, 30, 0, 2)), ("b", (615, 30, 1, 2))]
        );
    }

    #[test]
    fn blocks_stop_at_midnight() {
        assert_eq!(
            placed(&[item("a", 1410, 60), item("b", 1200, 720)]),
            [("a", (1410, 30, 1, 2)), ("b", (1200, 240, 0, 2))]
        );
    }

    #[test]
    fn the_longer_of_two_blocks_starting_together_comes_first() {
        assert_eq!(
            placed(&[item("short", 600, 15), item("long", 600, 90)]),
            [("long", (600, 90, 0, 2)), ("short", (600, 30, 1, 2))]
        );
    }

    #[test]
    fn the_grid_opens_at_the_workday_unless_it_is_late_or_early() {
        assert_eq!(initial_scroll_minute(None), 420);
        assert_eq!(initial_scroll_minute(Some(600)), 420);
        assert_eq!(initial_scroll_minute(Some(1259)), 420);
        assert_eq!(initial_scroll_minute(Some(1260)), 600);
        assert_eq!(initial_scroll_minute(Some(1410)), 600);
        assert_eq!(initial_scroll_minute(Some(320)), 240);
        assert_eq!(initial_scroll_minute(Some(30)), 0);
        assert_eq!(initial_scroll_minute(Some(419)), 300);
    }
}
