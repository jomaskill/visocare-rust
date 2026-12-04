use laravel::console::{Console, command};
use laravel::time::{Dates, ToSpan};

use crate::models::{Lead, LeadStatus};
use crate::support::privacy::{AFTER_INVITE_EXPIRY_RETENTION_MONTHS, UNINVITED_RETENTION_MONTHS};

// A zero-month window would erase the whole list on its first nightly run.
// The PHP app checks this at runtime because its windows are config values;
// here they are constants, so the build refuses one instead.
const _: () = assert!(UNINVITED_RETENTION_MONTHS > 0 && AFTER_INVITE_EXPIRY_RETENTION_MONTHS > 0);

/// Erase waitlist leads whose retention window has passed.
///
/// The two windows are the ones /privacidade publishes. An invited lead whose
/// invite never carried an expiry has no window to measure from and is kept
/// on purpose. The report names no one: it reaches the scheduler log.
#[command("leads:purge-stale")]
pub async fn purge_stale_leads(
    /// Report what would be erased without erasing.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let now = laravel::now();
    let uninvited_cutoff = now.minus(i64::from(UNINVITED_RETENTION_MONTHS).months()).timestamp();
    let expiry_cutoff = now
        .minus(i64::from(AFTER_INVITE_EXPIRY_RETENTION_MONTHS).months())
        .timestamp();

    let uninvited = Lead::query().filter(Lead::status.eq(LeadStatus::New) & Lead::created_at.lt(uninvited_cutoff));

    let expired_invites = Lead::query().filter(
        Lead::status.eq(LeadStatus::Invited)
            & Lead::invite_expires_at.is_not_null()
            & Lead::invite_expires_at.lt(expiry_cutoff),
    );

    let uninvited_count = if dry_run {
        uninvited.count().await?
    } else {
        uninvited.delete().await?
    };
    let expired_count = if dry_run {
        expired_invites.count().await?
    } else {
        expired_invites.delete().await?
    };

    console.line(format!(
        "Novo, sem convite há mais de {}: {uninvited_count}",
        months(UNINVITED_RETENTION_MONTHS)
    ));
    console.line(format!(
        "Convidado, com convite expirado há mais de {}: {expired_count}",
        months(AFTER_INVITE_EXPIRY_RETENTION_MONTHS)
    ));

    let total = uninvited_count + expired_count;

    console.new_line();
    console.info(if dry_run {
        format!("{total} lead(s) seriam apagados.")
    } else {
        format!("{total} lead(s) apagados.")
    });

    Ok(())
}

fn months(months: u32) -> String {
    if months == 1 {
        "1 mês".to_owned()
    } else {
        format!("{months} meses")
    }
}
