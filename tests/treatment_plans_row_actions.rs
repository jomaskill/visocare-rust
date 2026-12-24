use app::models::{TreatmentPlan, TreatmentPlanStatus, User};
use app::support::storage::PHOTOS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn a_plan_moves_through_its_statuses(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plan = TreatmentPlan::factory().recycle(&user).create().await?;

    for (status, expected) in [
        ("sent", TreatmentPlanStatus::Sent),
        ("approved", TreatmentPlanStatus::Approved),
        ("archived", TreatmentPlanStatus::Archived),
    ] {
        app.put(format!("/treatment-plans/{}/status", plan.id))
            .acting_as(&user)
            .from("/treatment-plans")
            .form([("status", status)])
            .await
            .assert_redirect_back_without_errors();

        assert_eq!(TreatmentPlan::find_or_fail(plan.id).await?.status, expected);
    }

    app.put(format!("/treatment-plans/{}/status", plan.id))
        .acting_as(&user)
        .form([("status", "esquecido")])
        .await
        .assert_invalid(&["status"]);

    Ok(())
}

#[laravel::test]
async fn duplicating_a_plan_makes_an_unshared_draft_copy(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plan = create!(TreatmentPlan::factory() {
        title: "Plano Original",
        markers: json!([{ "id": "pin_1", "label": "Botox" }]),
        total_price: 15_000,
        status: TreatmentPlanStatus::Approved,
        public_token: "public-token-123",
    })
    .recycle(&user)
    .await?;

    app.post(format!("/treatment-plans/{}/copies", plan.id))
        .acting_as(&user)
        .from("/treatment-plans")
        .await
        .assert_redirect_back_without_errors();

    let copy = TreatmentPlan::query()
        .filter(TreatmentPlan::title.eq("Plano Original (cópia)"))
        .first()
        .await?
        .expect("the copy");

    assert_eq!(copy.status, TreatmentPlanStatus::Draft);
    assert_eq!(copy.user_id, user.id);
    assert_eq!(copy.patient_id, plan.patient_id);
    assert_eq!(copy.public_token, None);
    assert_eq!(copy.total_price, 15_000);
    assert_eq!(copy.markers, plan.markers);

    Ok(())
}

#[laravel::test]
async fn a_plan_can_be_removed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plan = TreatmentPlan::factory().recycle(&user).create().await?;

    app.delete(format!("/treatment-plans/{}", plan.id))
        .acting_as(&user)
        .from("/treatment-plans")
        .await
        .assert_redirect_back_without_errors();

    assert!(TreatmentPlan::find(plan.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn removing_a_plan_deletes_its_background_once_no_copy_uses_it(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let shared = "user_ana/patients/maria/treatment-plans/backgrounds/bg_1.jpg";
    let others = "user_ana/patients/joana/treatment-plans/backgrounds/bg_2.jpg";
    let legacy = "treatment-plans/1/bg_legacy.jpg";

    for path in [shared, others, legacy] {
        storage::disk(PHOTOS)?.put(path, b"foto".to_vec()).await?;
    }

    let original = create!(TreatmentPlan::factory().recycle(&user) { background_image_path: shared }).await?;
    let copy = create!(TreatmentPlan::factory().recycle(&user) { background_image_path: shared }).await?;
    let from_php_disk = create!(TreatmentPlan::factory().recycle(&user) { background_image_path: legacy }).await?;
    let kept = create!(TreatmentPlan::factory().recycle(&user) { background_image_path: others }).await?;

    for (plan, shared_file_stays) in [(&original, true), (&copy, false), (&from_php_disk, false)] {
        app.delete(format!("/treatment-plans/{}", plan.id))
            .acting_as(&user)
            .from("/treatment-plans")
            .await
            .assert_redirect_back_without_errors();

        app.assert_model_missing(plan).await;

        if shared_file_stays {
            disk.assert_exists(shared).await;
        } else {
            disk.assert_missing(shared).await;
        }
    }

    app.assert_model_exists(&kept).await;
    disk.assert_exists(others).await;
    disk.assert_exists(legacy).await;

    Ok(())
}

#[laravel::test]
async fn a_plan_stays_while_its_background_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    // Every disk refuses a path that climbs out of its root.
    let plan = create!(TreatmentPlan::factory().recycle(&user) { background_image_path: "../fora.jpg" }).await?;

    app.delete(format!("/treatment-plans/{}", plan.id))
        .acting_as(&user)
        .from("/treatment-plans")
        .await
        .assert_redirect_back_without_errors();

    app.assert_model_exists(&plan).await;

    Ok(())
}

#[laravel::test]
async fn another_professionals_plans_are_out_of_reach(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plan = TreatmentPlan::factory().create().await?;

    app.put(format!("/treatment-plans/{}/status", plan.id))
        .acting_as(&user)
        .form([("status", "sent")])
        .await
        .assert_not_found();

    app.post(format!("/treatment-plans/{}/copies", plan.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    app.delete(format!("/treatment-plans/{}", plan.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    let untouched = TreatmentPlan::find_or_fail(plan.id).await?;
    assert_eq!(untouched.status, TreatmentPlanStatus::Draft);
    assert_eq!(TreatmentPlan::query().count().await?, 1);

    Ok(())
}
