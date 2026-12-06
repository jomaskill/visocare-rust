use app::models::{Patient, TreatmentPlan, TreatmentPlanStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn plan(user: &User, status: TreatmentPlanStatus) -> laravel::Result<TreatmentPlan> {
    let patient = create!(Patient::factory() { user: user }).await?;

    create!(TreatmentPlan::factory() { patient: &patient, user: user, status: status }).await
}

#[laravel::test]
async fn a_new_professional_has_nothing_pending(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Dashboard")
        .equals("pending.openBudgets", 0);

    Ok(())
}

#[laravel::test]
async fn open_budgets_count_only_the_professionals_drafts_and_sent_plans(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;

    plan(&user, TreatmentPlanStatus::Draft).await?;
    plan(&user, TreatmentPlanStatus::Sent).await?;
    plan(&user, TreatmentPlanStatus::Approved).await?;
    plan(&user, TreatmentPlanStatus::Rejected).await?;
    plan(&user, TreatmentPlanStatus::Archived).await?;
    plan(&other, TreatmentPlanStatus::Sent).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("pending.openBudgets", 2);

    Ok(())
}
