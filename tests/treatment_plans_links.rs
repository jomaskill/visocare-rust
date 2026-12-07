use app::models::{TreatmentPlan, TreatmentPlanStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;

fn link_url(plan: &TreatmentPlan) -> String {
    format!("/treatment-plans/{}/link", plan.id)
}

fn edit_page(plan: &TreatmentPlan) -> String {
    format!("/treatment-plans/{}/edit", plan.id)
}

#[laravel::test]
async fn generating_a_link_shares_the_plan_and_marks_it_sent(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plan = TreatmentPlan::factory().recycle(&user).create().await?;

    app.post(link_url(&plan))
        .acting_as(&user)
        .from(&edit_page(&plan))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("treatment-plans/Edit")
        .flash("toast", "Link gerado! Compartilhe com o paciente.")
        .equals("plan.sent", true);

    let plan = TreatmentPlan::find_or_fail(plan.id).await?;
    let token = plan.public_token.expect("a public token");

    assert_eq!(token.len(), 32);
    assert!(token.chars().all(|c| c.is_ascii_alphanumeric()));
    assert_eq!(plan.status, TreatmentPlanStatus::Sent);

    app.get(format!("/orcamento/{token}")).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn an_existing_link_is_kept(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plan = create!(TreatmentPlan::factory() {
        status: TreatmentPlanStatus::Approved,
        public_token: "public-token-123",
    })
    .recycle(&user)
    .await?;

    app.post(link_url(&plan))
        .acting_as(&user)
        .from(&edit_page(&plan))
        .await
        .assert_redirect_back_without_errors();

    let plan = TreatmentPlan::find_or_fail(plan.id).await?;

    assert_eq!(plan.public_token.as_deref(), Some("public-token-123"));
    assert_eq!(plan.status, TreatmentPlanStatus::Sent);

    Ok(())
}

#[laravel::test]
async fn another_professionals_plan_is_not_shared(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plan = TreatmentPlan::factory().create().await?;

    app.post(link_url(&plan)).acting_as(&user).await.assert_not_found();

    let untouched = TreatmentPlan::find_or_fail(plan.id).await?;
    assert_eq!(untouched.public_token, None);
    assert_eq!(untouched.status, TreatmentPlanStatus::Draft);

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) -> laravel::Result<()> {
    let plan = TreatmentPlan::factory().create().await?;

    app.post(link_url(&plan)).await.assert_redirect_to("/login");

    assert_eq!(TreatmentPlan::find_or_fail(plan.id).await?.public_token, None);

    Ok(())
}
