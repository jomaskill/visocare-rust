use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

async fn beta_tester_at(user: &User) -> laravel::Result<Option<Timestamp>> {
    Ok(User::query()
        .filter(User::id.eq(user.id))
        .first()
        .await?
        .expect("the user is still there")
        .beta_tester_at)
}

#[laravel::test]
async fn stamping_by_email_marks_every_matched_account_and_reports_each_one(app: Application) -> laravel::Result<()> {
    let professional = create!(User::factory() { email: "profissional@clinica.test" }).await?;
    let admin = create!(User::factory() { email: "admin@clinica.test" }).await?;

    app.command("users:stamp-beta profissional@clinica.test ADMIN@clinica.test")
        .await
        .assert_successful()
        .assert_output_contains("profissional@clinica.test marcado como beta tester.")
        .assert_output_contains("admin@clinica.test marcado como beta tester.")
        .assert_error_output_contains("2 conta(s) marcada(s), 0 já marcada(s).");

    assert!(beta_tester_at(&professional).await?.is_some());
    assert!(beta_tester_at(&admin).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn a_second_run_reports_the_accounts_as_already_marked_and_writes_nothing_new(
    app: Application,
) -> laravel::Result<()> {
    let stamped_at = Timestamp::from_second(laravel::now().minus(3.days()).timestamp().as_second())?;
    let user = create!(User::factory() {
        email: "beta@clinica.test",
        beta_tester_at: stamped_at,
    })
    .await?;

    app.command("users:stamp-beta beta@clinica.test")
        .await
        .assert_successful()
        .assert_output_contains("beta@clinica.test já é beta tester.")
        .assert_error_output_contains("0 conta(s) marcada(s), 1 já marcada(s).");

    assert_eq!(beta_tester_at(&user).await?, Some(stamped_at));

    Ok(())
}

#[laravel::test]
async fn an_unknown_address_fails_the_whole_run_and_stamps_nothing(app: Application) -> laravel::Result<()> {
    let known = create!(User::factory() { email: "conhecido@clinica.test" }).await?;

    app.command("users:stamp-beta conhecido@clinica.test fantasma@clinica.test")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("Conta(s) não encontrada(s): fantasma@clinica.test");

    assert_eq!(beta_tester_at(&known).await?, None);

    Ok(())
}

#[laravel::test]
async fn a_dry_run_reports_the_accounts_and_writes_nothing(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "seco@clinica.test" }).await?;

    app.command("users:stamp-beta seco@clinica.test --dry-run")
        .await
        .assert_successful()
        .assert_output_contains("seco@clinica.test seria marcado como beta tester.")
        .assert_error_output_contains("1 conta(s) seriam marcadas, 0 já marcada(s).");

    assert_eq!(beta_tester_at(&user).await?, None);

    Ok(())
}

#[laravel::test]
async fn at_least_one_address_is_required(app: Application) {
    assert_ne!(app.command("users:stamp-beta").await.exit_code(), 0);
}
