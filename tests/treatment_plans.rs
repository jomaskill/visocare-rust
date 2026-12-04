use app::models::{Patient, TreatmentPlan, TreatmentPlanStatus, User};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn a_new_plan_is_an_unpriced_unshared_draft(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plan = TreatmentPlan::factory().recycle(&user).create().await?;
    let patient = Patient::find_or_fail(plan.patient_id).await?;

    assert_eq!(plan.status, TreatmentPlanStatus::Draft);
    assert_eq!(plan.total_price, 0);
    assert_eq!(plan.markers, json!([]));
    assert_eq!(plan.public_token, None);
    assert_eq!(plan.user_id, user.id);
    assert_eq!(patient.user_id, Some(user.id));

    Ok(())
}

#[laravel::test]
async fn a_plan_reads_back_its_markers_total_and_status(_app: Application) -> laravel::Result<()> {
    let plan = create!(TreatmentPlan::factory() {
        markers: json!([{ "id": "pin_1", "label": "Botox" }]),
        total_price: 240_000,
        status: TreatmentPlanStatus::Approved,
    })
    .await?;

    let plan = TreatmentPlan::find_or_fail(plan.id).await?;

    assert_eq!(plan.markers, json!([{ "id": "pin_1", "label": "Botox" }]));
    assert_eq!(plan.formatted_total(), "R$ 2.400,00");
    assert_eq!(plan.status, TreatmentPlanStatus::Approved);

    let stored: String = db::table("treatment_plans").value("status").await?.expect("row");
    assert_eq!(stored, "approved");

    Ok(())
}

#[laravel::test]
async fn statuses_carry_the_php_labels(_app: Application) {
    let labels: Vec<_> = TreatmentPlanStatus::ALL.map(TreatmentPlanStatus::label).into();

    assert_eq!(labels, ["Rascunho", "Enviado", "Aprovado", "Rejeitado", "Arquivado"]);
}

#[laravel::test]
async fn plans_go_with_their_patient(_app: Application) -> laravel::Result<()> {
    let plan = TreatmentPlan::factory().create().await?;

    Patient::find_or_fail(plan.patient_id).await?.delete().await?;

    assert!(TreatmentPlan::find(plan.id).await?.is_none());

    Ok(())
}
