use app::models::{Appointment, Patient, Procedure, ProcedureCategory, ReturnIntervalUnit, User, UserReturnInterval};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

const TOXIN: ProcedureCategory = ProcedureCategory::BotulinumToxin;

fn row(category: &str, off: bool, amount: &str, unit: &str) -> [(String, String); 3] {
    [
        (format!("intervals[{category}][off]"), off.to_string()),
        (format!("intervals[{category}][amount]"), amount.to_owned()),
        (format!("intervals[{category}][unit]"), unit.to_owned()),
    ]
}

fn on_september_16(app: &Application) -> laravel::Result<()> {
    app.travel_to(civil::date(2026, 9, 16).at(10, 0, 0, 0).in_tz("America/Sao_Paulo")?);

    Ok(())
}

async fn treated(patient: &Patient, category: ProcedureCategory, on: civil::Date) -> laravel::Result<Procedure> {
    create!(Procedure::factory() {
        patient: patient,
        category: category,
        procedure_date: on,
    })
    .await
}

async fn stored(user: &User, category: ProcedureCategory) -> laravel::Result<Option<UserReturnInterval>> {
    UserReturnInterval::query()
        .filter(UserReturnInterval::user_id.eq(user.id))
        .filter(UserReturnInterval::category.eq(category))
        .first()
        .await
}

#[laravel::test]
async fn the_catalogue_page_starts_from_the_professionals_intervals(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    UserReturnInterval::factory()
        .for_(UserReturnInterval::user, &user)
        .weeks(6)
        .create()
        .await?;

    app.get("/settings/catalog")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/Catalog")
        .has_count("intervals", 13)
        .equals("intervals.0.category", "toxina_botulinica")
        .equals("intervals.0.label", "Toxina Botulínica")
        .equals("intervals.0.amount", "6")
        .equals("intervals.0.unit", "weeks")
        .equals("intervals.0.defaultAmount", 4)
        .equals("intervals.12.category", "other")
        .equals("intervals.12.off", true)
        .equals("intervals.12.amount", "");

    Ok(())
}

#[laravel::test]
async fn a_default_setting_keeps_no_row(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    UserReturnInterval::factory()
        .for_(UserReturnInterval::user, &user)
        .create()
        .await?;

    app.put("/settings/return-intervals")
        .acting_as(&user)
        .from("/settings/catalog")
        .form(row("toxina_botulinica", false, "4", "months"))
        .await
        .assert_redirect_back_without_errors();

    assert!(stored(&user, TOXIN).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn the_same_amount_in_weeks_is_stored(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/settings/return-intervals")
        .acting_as(&user)
        .from("/settings/catalog")
        .form(row("toxina_botulinica", false, "4", "weeks"))
        .await
        .assert_redirect_back_without_errors();

    let saved = stored(&user, TOXIN).await?.expect("a stored interval");

    assert_eq!(
        (saved.tracked, saved.amount, saved.unit),
        (true, Some(4), ReturnIntervalUnit::Weeks)
    );

    Ok(())
}

#[laravel::test]
async fn outro_is_stored_only_when_tracked(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/settings/return-intervals")
        .acting_as(&user)
        .form(row("other", false, "2", "months"))
        .await;

    assert_eq!(
        stored(&user, ProcedureCategory::Other)
            .await?
            .and_then(|row| row.amount),
        Some(2)
    );

    app.put("/settings/return-intervals")
        .acting_as(&user)
        .form(row("other", true, "", "months"))
        .await;

    assert!(stored(&user, ProcedureCategory::Other).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn switching_a_category_off_remembers_an_amount_in_range(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/settings/return-intervals")
        .acting_as(&user)
        .form(row("toxina_botulinica", true, "6", "months"))
        .await;

    let saved = stored(&user, TOXIN).await?.expect("a stored interval");
    assert_eq!((saved.tracked, saved.amount), (false, Some(6)));

    app.put("/settings/return-intervals")
        .acting_as(&user)
        .form(row("toxina_botulinica", true, "99", "months"))
        .await;

    let saved = stored(&user, TOXIN).await?.expect("a stored interval");
    assert_eq!((saved.tracked, saved.amount), (false, None));

    Ok(())
}

#[laravel::test]
async fn amounts_out_of_range_are_rejected_and_nothing_is_saved(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for (amount, unit) in [
        ("0", "months"),
        ("37", "months"),
        ("53", "weeks"),
        ("", "months"),
        ("abc", "months"),
    ] {
        let mut form = row("toxina_botulinica", false, "6", "months").to_vec();
        form.extend(row("skinbooster", false, amount, unit));

        app.put("/settings/return-intervals")
            .acting_as(&user)
            .from("/settings/catalog")
            .form(form)
            .await
            .assert_invalid(&["intervals.skinbooster.amount"]);
    }

    assert_eq!(UserReturnInterval::query().count().await?, 0);

    app.put("/settings/return-intervals")
        .acting_as(&user)
        .from("/settings/catalog")
        .form(row("peel", false, "53", "weeks"))
        .await
        .assert_invalid_messages(&[("intervals.peel.amount", "Informe um número inteiro de 1 a 52 semanas.")]);

    Ok(())
}

#[laravel::test]
async fn the_edges_of_each_unit_are_accepted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for (amount, unit) in [("1", "months"), ("36", "months"), ("1", "weeks"), ("52", "weeks")] {
        app.put("/settings/return-intervals")
            .acting_as(&user)
            .from("/settings/catalog")
            .form(row("toxina_botulinica", false, amount, unit))
            .await
            .assert_redirect_back_without_errors();

        assert_eq!(
            stored(&user, TOXIN).await?.and_then(|row| row.amount),
            amount.parse().ok()
        );
    }

    Ok(())
}

#[laravel::test]
async fn another_professionals_intervals_are_untouched(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    UserReturnInterval::factory()
        .for_(UserReturnInterval::user, &other)
        .create()
        .await?;

    app.put("/settings/return-intervals")
        .acting_as(&user)
        .form(row("toxina_botulinica", false, "4", "months"))
        .await;

    assert_eq!(stored(&other, TOXIN).await?.and_then(|row| row.amount), Some(2));

    Ok(())
}

#[laravel::test]
async fn guests_cannot_save_intervals(app: Application) -> laravel::Result<()> {
    app.put("/settings/return-intervals")
        .form(row("toxina_botulinica", false, "2", "months"))
        .await
        .assert_redirect_to("/login");

    assert_eq!(UserReturnInterval::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_change_that_moves_patients_asks_for_confirmation_first(app: Application) -> laravel::Result<()> {
    on_september_16(&app)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    treated(&patient, TOXIN, civil::date(2026, 8, 10)).await?;

    let archived = create!(Patient::factory().archived() { user: &user }).await?;
    treated(&archived, TOXIN, civil::date(2026, 8, 10)).await?;
    let someone_elses = Patient::factory().create().await?;
    treated(&someone_elses, TOXIN, civil::date(2026, 8, 10)).await?;

    app.put("/settings/return-intervals")
        .acting_as(&user)
        .from("/settings/catalog")
        .form(row("toxina_botulinica", false, "4", "weeks"))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("intervalImpact", "1 paciente passa a ter retorno em atraso")
        .missing_flash("toast");

    assert!(stored(&user, TOXIN).await?.is_none());

    let mut confirmed = row("toxina_botulinica", false, "4", "weeks").to_vec();
    confirmed.push(("confirmed".to_owned(), "true".to_owned()));

    app.put("/settings/return-intervals")
        .acting_as(&user)
        .from("/settings/catalog")
        .form(confirmed)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Intervalos de retorno salvos.");

    assert_eq!(
        stored(&user, TOXIN).await?.map(|row| row.unit),
        Some(ReturnIntervalUnit::Weeks)
    );

    Ok(())
}

#[laravel::test]
async fn the_impact_counts_patients_entering_and_leaving(app: Application) -> laravel::Result<()> {
    on_september_16(&app)?;
    let user = User::factory().create().await?;

    let entering = create!(Patient::factory() { user: &user }).await?;
    treated(&entering, TOXIN, civil::date(2026, 8, 10)).await?;

    for _ in 0..2 {
        let leaving = create!(Patient::factory() { user: &user }).await?;
        treated(&leaving, ProcedureCategory::BioStimulator, civil::date(2024, 1, 1)).await?;
    }

    let mut form = row("toxina_botulinica", false, "4", "weeks").to_vec();
    form.extend(row("bio_stimulator", true, "", "months"));

    app.put("/settings/return-intervals")
        .acting_as(&user)
        .from("/settings/catalog")
        .form(form)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash(
            "intervalImpact",
            "1 paciente passa a ter retorno em atraso · 2 deixam de ter",
        );

    Ok(())
}

#[laravel::test]
async fn patients_already_booked_are_left_out_of_the_impact(app: Application) -> laravel::Result<()> {
    on_september_16(&app)?;
    let user = User::factory().create().await?;

    let booked = create!(Patient::factory() { user: &user }).await?;
    treated(&booked, TOXIN, civil::date(2026, 8, 10)).await?;
    create!(Appointment::factory().on(civil::date(2026, 9, 20), None) { user: &user, patient: &booked }).await?;

    let cancelled = create!(Patient::factory() { user: &user }).await?;
    treated(&cancelled, TOXIN, civil::date(2026, 8, 10)).await?;
    create!(Appointment::factory().on(civil::date(2026, 9, 20), None).cancelled() {
        user: &user,
        patient: &cancelled,
    })
    .await?;

    app.put("/settings/return-intervals")
        .acting_as(&user)
        .from("/settings/catalog")
        .form(row("toxina_botulinica", false, "4", "weeks"))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("intervalImpact", "1 paciente passa a ter retorno em atraso");

    Ok(())
}

#[laravel::test]
async fn a_change_that_moves_nobody_saves_straight_away(app: Application) -> laravel::Result<()> {
    on_september_16(&app)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    treated(&patient, TOXIN, civil::date(2020, 1, 1)).await?;

    app.put("/settings/return-intervals")
        .acting_as(&user)
        .from("/settings/catalog")
        .form(row("toxina_botulinica", false, "5", "months"))
        .follow_redirects()
        .await
        .assert_inertia()
        .missing_flash("intervalImpact")
        .flash("toast", "Intervalos de retorno salvos.");

    assert_eq!(stored(&user, TOXIN).await?.and_then(|row| row.amount), Some(5));

    Ok(())
}
