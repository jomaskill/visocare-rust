use app::models::{Lead, LeadStatus};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn months_ago(months: i64) -> Timestamp {
    laravel::now().minus(months.months()).timestamp()
}

async fn exists(lead: &Lead) -> laravel::Result<bool> {
    Ok(Lead::query().filter(Lead::id.eq(lead.id)).count().await? == 1)
}

#[laravel::test]
async fn a_dry_run_reports_the_stale_leads_and_deletes_nothing(app: Application) -> laravel::Result<()> {
    create!(Lead::factory() { created_at: months_ago(13) }).await?;
    create!(Lead::factory() { created_at: months_ago(13) }).await?;

    app.command("leads:purge-stale --dry-run")
        .await
        .assert_successful()
        .assert_output_contains("Novo, sem convite há mais de 12 meses: 2")
        .assert_output_contains("Convidado, com convite expirado há mais de 6 meses: 0")
        .assert_error_output_contains("2 lead(s) seriam apagados.");

    assert_eq!(Lead::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn never_invited_leads_go_once_their_window_passes(app: Application) -> laravel::Result<()> {
    let stale = create!(Lead::factory() { created_at: months_ago(13) }).await?;
    let recent = create!(Lead::factory() { created_at: months_ago(11) }).await?;

    app.command("leads:purge-stale")
        .await
        .assert_successful()
        .assert_output_contains("Novo, sem convite há mais de 12 meses: 1")
        .assert_error_output_contains("1 lead(s) apagados.");

    assert!(!exists(&stale).await?);
    assert!(exists(&recent).await?);

    Ok(())
}

#[laravel::test]
async fn a_registered_lead_survives_the_expired_invite_purge_while_an_invited_one_does_not(
    app: Application,
) -> laravel::Result<()> {
    let invited = create!(Lead::factory() {
        status: LeadStatus::Invited,
        created_at: months_ago(13),
        invite_expires_at: months_ago(7),
    })
    .await?;
    let registered = create!(Lead::factory() {
        status: LeadStatus::Registered,
        created_at: months_ago(13),
        invite_expires_at: months_ago(7),
    })
    .await?;

    app.command("leads:purge-stale")
        .await
        .assert_successful()
        .assert_output_contains("Convidado, com convite expirado há mais de 6 meses: 1");

    assert!(!exists(&invited).await?);
    assert!(exists(&registered).await?);

    Ok(())
}

#[laravel::test]
async fn an_invite_still_inside_its_window_or_without_an_expiry_is_kept(app: Application) -> laravel::Result<()> {
    let recently_expired = create!(Lead::factory() {
        status: LeadStatus::Invited,
        created_at: months_ago(13),
        invite_expires_at: months_ago(5),
    })
    .await?;
    let never_expiring = create!(Lead::factory() {
        status: LeadStatus::Invited,
        created_at: months_ago(24),
    })
    .await?;

    app.command("leads:purge-stale")
        .await
        .assert_successful()
        .assert_error_output_contains("0 lead(s) apagados.");

    assert!(exists(&recently_expired).await?);
    assert!(exists(&never_expiring).await?);

    Ok(())
}

#[laravel::test]
async fn the_report_names_no_one(app: Application) -> laravel::Result<()> {
    let lead = create!(Lead::factory() { created_at: months_ago(13) }).await?;

    app.command("leads:purge-stale")
        .await
        .assert_successful()
        .assert_output_missing(&lead.name)
        .assert_output_missing(&lead.email)
        .assert_error_output_missing(&lead.name)
        .assert_error_output_missing(&lead.email);

    Ok(())
}
