mod inspire;
mod purge_stale_leads;
mod seed_default_catalogs;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();

    // /privacidade promises never-invited and expired-invite leads are erased
    // once their windows pass; this nightly run is what keeps that promise.
    schedule
        .command("leads:purge-stale")
        .daily_at("04:10")
        .without_overlapping();
}
