mod audit_patient_cpf;
mod check_launch_readiness;
mod check_signature_configuration;
mod inspire;
mod migrate_face_drawing_data;
mod purge_expired_patient_records;
mod purge_mcp_history;
mod purge_stale_leads;
mod seed_default_catalogs;
mod stamp_beta_testers;
mod verify_signature_archives;

use laravel::event::Event;
use laravel::schedule::{self, Schedule, TaskResult};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    // A signature nobody ever checks is a promise nobody ever tested, so the
    // archived bytes are re-hashed nightly and a mismatch is shouted about.
    schedule
        .command("signatures:verify")
        .daily_at("03:30")
        .without_overlapping()
        .on_failure(async |_: Event<TaskResult>| {
            tracing::error!("signatures:verify reported archived documents that no longer match their recorded hash");
        });

    // /privacidade promises never-invited and expired-invite leads are erased
    // once their windows pass; this nightly run is what keeps that promise.
    schedule
        .command("leads:purge-stale")
        .daily_at("04:10")
        .without_overlapping();

    schedule.command("mcp:purge").daily_at("04:20").without_overlapping();

    // Google Agenda changes reach VisoCare by push channel when one is open,
    // and by this polling sweep otherwise (and as a net for lost pings).
    schedule
        .job(crate::jobs::google_calendar::ReconcileDueGoogleCalendars)
        .every_minute()
        .without_overlapping();

    // Push channels last a week; renew them a day before they lapse.
    schedule
        .job(crate::jobs::google_calendar::RenewGoogleCalendarChannels)
        .hourly()
        .without_overlapping();
}
