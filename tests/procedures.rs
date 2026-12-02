use app::models::{Patient, PaymentMethod, PhotoLabel, Procedure, ProcedureCategory, ProcedurePhoto, ProcedureReturn};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn a_procedure_reads_back_its_category_payment_and_markers(_app: Application) -> laravel::Result<()> {
    let procedure = create!(Procedure::factory().paid(45_000, PaymentMethod::Card) {
        category: ProcedureCategory::BotulinumToxin,
        markers: json!([{ "x": 0.42, "y": 0.31, "units": 4 }]),
    })
    .await?;

    let procedure = Procedure::find_or_fail(procedure.id).await?;

    assert_eq!(procedure.category, ProcedureCategory::BotulinumToxin);
    assert_eq!(procedure.payment_method, Some(PaymentMethod::Card));
    assert_eq!(procedure.formatted_price().as_deref(), Some("R$ 450,00"));
    assert!(procedure.is_paid());
    assert_eq!(procedure.markers, Some(json!([{ "x": 0.42, "y": 0.31, "units": 4 }])));

    Ok(())
}

#[laravel::test]
async fn stored_values_match_the_php_app(_app: Application) -> laravel::Result<()> {
    let procedure = create!(Procedure::factory().paid(100, PaymentMethod::Pix) {
        category: ProcedureCategory::BotulinumToxin,
    })
    .await?;
    create!(ProcedurePhoto::factory() { procedure: &procedure, label: PhotoLabel::FollowUp15Days }).await?;

    let category: String = db::table("procedures").value("category").await?.expect("row");
    let method: String = db::table("procedures").value("payment_method").await?.expect("row");
    let label: String = db::table("procedure_photos").value("label").await?.expect("row");

    assert_eq!(
        (category.as_str(), method.as_str(), label.as_str()),
        ("toxina_botulinica", "pix", "retorno_15d")
    );

    Ok(())
}

#[laravel::test]
async fn a_new_procedure_is_unpriced_and_unpaid(_app: Application) -> laravel::Result<()> {
    let procedure = Procedure::factory().create().await?;

    assert_eq!(procedure.formatted_price(), None);
    assert!(!procedure.is_paid());

    Ok(())
}

#[laravel::test]
async fn photos_and_returns_hang_off_their_procedure(_app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    create!(ProcedurePhoto::factory() { procedure: &procedure }).await?;
    create!(ProcedurePhoto::factory() { procedure: &procedure }).await?;
    create!(ProcedureReturn::factory() { procedure: &procedure }).await?;
    Procedure::factory().create().await?;

    assert_eq!(patient.procedures().count().await?, 1);
    assert_eq!(procedure.photos().count().await?, 2);
    assert_eq!(procedure.returns().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn only_other_has_no_default_lifespan(_app: Application) {
    assert_eq!(ProcedureCategory::BotulinumToxin.lifespan_months(), Some(4));
    assert_eq!(ProcedureCategory::PdoFarpado.lifespan_months(), Some(18));
    assert_eq!(ProcedureCategory::Other.lifespan_months(), None);
    assert_eq!(
        ProcedureCategory::ALL
            .iter()
            .filter(|category| category.lifespan_months().is_none())
            .count(),
        1
    );
}
