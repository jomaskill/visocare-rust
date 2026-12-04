use app::models::{
    Patient, Procedure, ProcedureCategory, ProcedureReturn, ReturnIntervalUnit, User, UserReturnInterval,
};
use app::support::returns::{ReturnIntervalSetting, ReturnIntervals, ReturnLabel, ReturnProjection};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

const TOXIN: ProcedureCategory = ProcedureCategory::BotulinumToxin;

async fn treated(patient: &Patient, category: ProcedureCategory, on: civil::Date) -> laravel::Result<Procedure> {
    create!(Procedure::factory() {
        patient: patient,
        category: category,
        procedure_date: on,
    })
    .await
}

fn returns(projections: &[ReturnProjection]) -> Vec<(i64, ProcedureCategory, civil::Date)> {
    projections
        .iter()
        .map(|projection| (projection.patient_id, projection.category, projection.expected_return))
        .collect()
}

#[laravel::test]
async fn the_newest_procedure_in_each_category_sets_the_return(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    treated(&patient, TOXIN, civil::date(2026, 1, 10)).await?;
    treated(&patient, TOXIN, civil::date(2026, 5, 13)).await?;
    treated(&patient, ProcedureCategory::Microagulhamento, civil::date(2026, 6, 10)).await?;
    let with_return = treated(&patient, TOXIN, civil::date(2026, 3, 1)).await?;
    create!(ProcedureReturn::factory() { procedure: &with_return }).await?;

    let projections = ReturnProjection::for_patient(&patient, None).await?;

    assert_eq!(
        returns(&projections),
        [
            (
                patient.id,
                ProcedureCategory::Microagulhamento,
                civil::date(2026, 9, 10)
            ),
            (patient.id, TOXIN, civil::date(2026, 9, 13)),
        ],
    );

    Ok(())
}

#[laravel::test]
async fn two_procedures_on_the_same_day_project_once(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    treated(&patient, TOXIN, civil::date(2026, 5, 13)).await?;
    treated(&patient, TOXIN, civil::date(2026, 5, 13)).await?;

    assert_eq!(ReturnProjection::for_patient(&patient, None).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn categories_without_a_lifespan_project_nothing(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let untreated = create!(Patient::factory() { user: &user }).await?;
    let other = create!(Patient::factory() { user: &user }).await?;

    treated(&other, ProcedureCategory::Other, civil::date(2026, 7, 16)).await?;

    assert!(ReturnProjection::for_patient(&untreated, None).await?.is_empty());
    assert!(ReturnProjection::for_patient(&other, None).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_professionals_own_interval_replaces_the_default(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let colleague = User::factory().create().await?;
    create!(UserReturnInterval::factory().weeks(2) { user: &user, category: TOXIN }).await?;
    create!(UserReturnInterval::factory().off() { user: &user, category: ProcedureCategory::Peel }).await?;
    create!(UserReturnInterval::factory() {
        user: &user,
        category: ProcedureCategory::Other,
        amount: 3,
    })
    .await?;

    let mine = create!(Patient::factory() { user: &user }).await?;
    let theirs = create!(Patient::factory() { user: &colleague }).await?;

    for patient in [&mine, &theirs] {
        treated(patient, TOXIN, civil::date(2026, 8, 1)).await?;
        treated(patient, ProcedureCategory::Peel, civil::date(2026, 8, 1)).await?;
        treated(patient, ProcedureCategory::Other, civil::date(2026, 8, 1)).await?;
    }

    assert_eq!(
        returns(&ReturnProjection::for_patient(&mine, None).await?),
        [
            (mine.id, TOXIN, civil::date(2026, 8, 15)),
            (mine.id, ProcedureCategory::Other, civil::date(2026, 11, 1)),
        ],
    );
    assert_eq!(
        returns(&ReturnProjection::for_patient(&theirs, None).await?),
        [
            (theirs.id, ProcedureCategory::Peel, civil::date(2026, 9, 1)),
            (theirs.id, TOXIN, civil::date(2026, 12, 1)),
        ],
    );

    let intervals = ReturnIntervals::for_user(user.id).await?;
    let peel = intervals.setting(ProcedureCategory::Peel);

    assert!(!intervals.is_tracked(ProcedureCategory::Peel));
    assert_eq!((peel.amount, peel.unit), (Some(2), ReturnIntervalUnit::Months));

    Ok(())
}

#[laravel::test]
async fn the_range_holds_only_the_professionals_active_patients(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let on_start = create!(Patient::factory() { user: &user }).await?;
    let on_end = create!(Patient::factory() { user: &user }).await?;
    let after = create!(Patient::factory() { user: &user }).await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;
    let someone_elses = Patient::factory().create().await?;

    treated(&on_end, TOXIN, civil::date(2026, 5, 30)).await?;
    treated(&on_start, TOXIN, civil::date(2026, 5, 1)).await?;
    treated(&after, TOXIN, civil::date(2026, 6, 1)).await?;
    treated(&archived, TOXIN, civil::date(2026, 5, 10)).await?;
    treated(&someone_elses, TOXIN, civil::date(2026, 5, 10)).await?;

    let projections = ReturnProjection::in_range(&user, civil::date(2026, 9, 1), civil::date(2026, 9, 30)).await?;

    assert_eq!(
        returns(&projections),
        [
            (on_start.id, TOXIN, civil::date(2026, 9, 1)),
            (on_end.id, TOXIN, civil::date(2026, 9, 30)),
        ],
    );
    assert_eq!(projections[0].patient_name, on_start.name);

    Ok(())
}

#[laravel::test]
async fn nothing_is_projected_when_every_category_is_off(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    for category in ProcedureCategory::ALL {
        create!(UserReturnInterval::factory().off() { user: &user, category: category }).await?;
    }

    treated(&patient, TOXIN, civil::date(2026, 8, 10)).await?;

    assert!(ReturnProjection::for_patient(&patient, None).await?.is_empty());
    assert!(
        ReturnProjection::in_range(&user, civil::date(2020, 1, 1), civil::date(2030, 1, 1))
            .await?
            .is_empty()
    );

    Ok(())
}

#[laravel::test]
async fn another_professionals_intervals_are_refused(_app: Application) -> laravel::Result<()> {
    let patient = create!(Patient::factory() { user: User::factory() }).await?;
    let colleague = User::factory().create().await?;
    let theirs = ReturnIntervals::for_user(colleague.id).await?;

    assert!(ReturnProjection::for_patient(&patient, Some(&theirs)).await.is_err());

    Ok(())
}

#[laravel::test]
async fn a_draft_changes_one_category_without_saving(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(UserReturnInterval::factory() { user: &user, category: TOXIN }).await?;

    let draft = ReturnIntervals::for_user(user.id)
        .await?
        .with_settings(&[ReturnIntervalSetting {
            category: ProcedureCategory::Peel,
            tracked: true,
            amount: Some(2),
            unit: ReturnIntervalUnit::Weeks,
        }]);

    assert_eq!(draft.setting(ProcedureCategory::Peel).unit, ReturnIntervalUnit::Weeks);
    assert_eq!(draft.setting(TOXIN).amount, Some(2));
    assert_eq!(UserReturnInterval::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn the_label_names_the_most_overdue_return(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let today = civil::date(2026, 9, 16);

    let overdue = create!(Patient::factory() { user: &user }).await?;
    treated(&overdue, TOXIN, civil::date(2026, 5, 13)).await?;

    assert_eq!(
        ReturnProjection::label_for(&ReturnProjection::for_patient(&overdue, None).await?, today),
        Some(ReturnLabel {
            label: "13 set".into(),
            overdue: true,
            days: Some(3),
            extra: 0,
        }),
    );

    let twice = create!(Patient::factory() { user: &user }).await?;
    treated(&twice, ProcedureCategory::Microagulhamento, civil::date(2026, 6, 10)).await?;
    treated(&twice, TOXIN, civil::date(2026, 5, 5)).await?;

    assert_eq!(
        ReturnProjection::label_for(&ReturnProjection::for_patient(&twice, None).await?, today),
        Some(ReturnLabel {
            label: "5 set".into(),
            overdue: true,
            days: Some(11),
            extra: 1,
        }),
    );

    let upcoming = create!(Patient::factory() { user: &user }).await?;
    treated(&upcoming, TOXIN, civil::date(2026, 9, 1)).await?;

    let label = ReturnProjection::label_for(&ReturnProjection::for_patient(&upcoming, None).await?, today)
        .expect("a return is projected");

    assert_eq!(
        (label.label.as_str(), label.overdue, label.days),
        ("1 jan", false, None)
    );

    assert_eq!(ReturnProjection::label_for(&[], today), None);

    Ok(())
}

#[laravel::test]
async fn a_return_due_today_is_overdue(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    treated(&patient, TOXIN, civil::date(2026, 5, 16)).await?;

    let projections = ReturnProjection::for_patient(&patient, None).await?;

    assert!(projections[0].is_overdue(civil::date(2026, 9, 16)));
    assert!(!projections[0].is_overdue(civil::date(2026, 9, 15)));

    Ok(())
}
