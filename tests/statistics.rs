use app::models::{Patient, Procedure, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::json;

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

fn date(value: &str) -> civil::Date {
    value.parse().expect("a valid date")
}

async fn seed(patient: &Patient, rows: &[(&str, Option<i32>)]) -> laravel::Result<()> {
    for (day, price) in rows {
        create!(Procedure::factory() { patient: patient, procedure_date: date(day), price: *price }).await?;
    }

    Ok(())
}

/// Noon in São Paulo on 14 November 2026, with the PHP suite's procedures.
async fn professional(app: &Application) -> laravel::Result<(User, Patient)> {
    app.travel_to(at("2026-11-14T15:00:00Z"));

    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    seed(
        &patient,
        &[
            ("2026-01-01", Some(10_000)),
            ("2026-03-15", Some(25_050)),
            ("2026-03-20", None),
            ("2026-12-31", Some(0)),
            ("2025-12-31", Some(99_900)),
            ("2027-01-01", Some(5_000)),
        ],
    )
    .await?;

    Ok((user, patient))
}

#[laravel::test]
async fn guests_are_redirected_to_the_login_page(app: Application) {
    app.get("/statistics").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn counts_and_sums_are_bucketed_by_month_within_the_current_year(app: Application) -> laravel::Result<()> {
    let (user, _) = professional(&app).await?;

    app.get("/statistics")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("statistics/Index")
        .equals("year", 2026)
        .equals("onlyWithPrice", false)
        .equals("total.count", 4)
        .equals("total.value", "R$ 350,50")
        .has_count("months", 12)
        .equals("months.0.label", "Janeiro")
        .equals("months.0.countLabel", "1 procedimento")
        .equals("months.0.value", "R$ 100,00")
        .equals("months.1.count", 0)
        .equals("months.1.countLabel", "0 procedimentos")
        .equals("months.1.value", "R$ 0,00")
        .equals("months.2.label", "Março")
        .equals("months.2.countLabel", "2 procedimentos")
        .equals("months.2.value", "R$ 250,50")
        .equals("months.11.label", "Dezembro")
        .equals("months.11.count", 1)
        .equals("months.11.value", "R$ 0,00");

    Ok(())
}

#[laravel::test]
async fn another_professional_never_changes_the_numbers(app: Application) -> laravel::Result<()> {
    let (user, _) = professional(&app).await?;
    let other = create!(Patient::factory() { user: User::factory() }).await?;
    seed(&other, &[("2026-03-10", Some(50_000))]).await?;

    app.get("/statistics")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("total.count", 4)
        .equals("total.value", "R$ 350,50")
        .equals("months.2.count", 2);

    Ok(())
}

#[laravel::test]
async fn archived_patients_are_left_out(app: Application) -> laravel::Result<()> {
    let (user, _) = professional(&app).await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;
    seed(&archived, &[("2026-03-10", Some(50_000)), ("2020-05-01", Some(100))]).await?;

    app.get("/statistics")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("total.count", 4)
        .equals("availableYears", json!([2026, 2025]));

    Ok(())
}

#[laravel::test]
async fn the_year_select_offers_every_year_from_the_first_procedure(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional(&app).await?;
    seed(&patient, &[("2024-05-10", Some(100))]).await?;
    let other = create!(Patient::factory() { user: User::factory() }).await?;
    seed(&other, &[("2019-02-01", Some(100))]).await?;

    app.get("/statistics")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("availableYears", json!([2026, 2025, 2024]));

    Ok(())
}

#[laravel::test]
async fn a_professional_without_procedures_gets_the_current_year(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-11-14T15:00:00Z"));
    let newcomer = User::factory().create().await?;

    app.get("/statistics")
        .acting_as(&newcomer)
        .await
        .assert_inertia()
        .equals("year", 2026)
        .equals("availableYears", json!([2026]))
        .equals("total.count", 0);

    Ok(())
}

#[laravel::test]
async fn choosing_a_year_reports_that_year(app: Application) -> laravel::Result<()> {
    let (user, _) = professional(&app).await?;

    app.get("/statistics?ano=2025")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("year", 2025)
        .equals("total.count", 1)
        .equals("total.value", "R$ 999,00")
        .equals("months.11.value", "R$ 999,00");

    Ok(())
}

#[laravel::test]
async fn a_tampered_year_snaps_back_to_the_current_year(app: Application) -> laravel::Result<()> {
    let (user, _) = professional(&app).await?;

    for tampered in ["1990", "2030", "abc"] {
        app.get(format!("/statistics?ano={tampered}"))
            .acting_as(&user)
            .await
            .assert_inertia()
            .equals("year", 2026)
            .equals("total.count", 4);
    }

    Ok(())
}

#[laravel::test]
async fn the_current_year_follows_sao_paulo_rather_than_utc(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-01T01:00:00Z"));
    let user = User::factory().create().await?;

    app.get("/statistics")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("year", 2026);

    Ok(())
}

#[laravel::test]
async fn only_with_value_drops_unpriced_procedures_and_keeps_zero_priced_ones(app: Application) -> laravel::Result<()> {
    let (user, _) = professional(&app).await?;

    app.get("/statistics?com_valor=true")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("onlyWithPrice", true)
        .equals("total.count", 3)
        .equals("total.value", "R$ 350,50")
        .equals("months.2.count", 1)
        .equals("months.11.count", 1);

    Ok(())
}
