use app::models::{Patient, TreatmentPlan, TreatmentPlanStatus, User};
use app::support::storage::PHOTOS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const TOKEN: &str = "aB3dE5gH7jK9mN1pQ3sT5vW7yZ9bC1dF";

async fn shared_plan(markers: Value, total_price: i32) -> laravel::Result<TreatmentPlan> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Maria Silva" }).await?;

    create!(TreatmentPlan::factory() {
        patient: &patient,
        user: &user,
        title: "Plano Facial Maria",
        markers: markers,
        total_price: total_price,
        status: TreatmentPlanStatus::Sent,
        public_token: TOKEN,
    })
    .await
}

#[laravel::test]
async fn an_unknown_token_is_not_found(app: Application) -> laravel::Result<()> {
    shared_plan(json!([]), 0).await?;

    app.get("/orcamento/invalid-token").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_plan_opens_without_an_account(app: Application) -> laravel::Result<()> {
    shared_plan(json!([]), 0).await?;

    app.get(format!("/orcamento/{TOKEN}"))
        .await
        .assert_ok()
        .assert_inertia()
        .component("treatment-plans/PublicView")
        .equals("title", "Plano Facial Maria")
        .equals("patientName", "Maria Silva")
        .equals("backgroundUrl", Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_page_is_kept_out_of_search_results(app: Application) -> laravel::Result<()> {
    shared_plan(json!([]), 0).await?;

    app.get(format!("/orcamento/{TOKEN}"))
        .await
        .assert_ok()
        .assert_see("noindex, nofollow")
        .assert_see("Meu Orçamento");

    Ok(())
}

#[laravel::test]
async fn the_services_are_broken_down_by_phase_with_the_plan_total(app: Application) -> laravel::Result<()> {
    shared_plan(
        json!([
            { "id": "p2", "x": 60.0, "y": 40.0, "label": "Preenchimento", "unit": "ml", "quantity": 1.5, "unit_price": 120000, "phase": 2 },
            { "id": "p1", "x": 50.0, "y": 50.0, "label": "Botox", "unit": "unidade", "quantity": 10, "unit_price": 2800, "phase": 1 },
            { "id": "n1", "type": "text", "x": 20.0, "y": 20.0, "text": "Avaliar simetria" },
        ]),
        208_000,
    )
    .await?;

    app.get(format!("/orcamento/{TOKEN}"))
        .await
        .assert_inertia()
        .has_count("markers", 3)
        .has_count("phases", 2)
        .equals("phases.0.phase", 1)
        .equals("phases.0.total", "R$ 280,00")
        .equals("phases.0.services.0.label", "Botox")
        .equals("phases.0.services.0.quantity", "10")
        .equals("phases.0.services.0.unit", "unidades")
        .equals("phases.0.services.0.unitPrice", "R$ 28,00")
        .equals("phases.1.phase", 2)
        .equals("phases.1.services.0.label", "Preenchimento")
        .equals("phases.1.services.0.quantity", "1,5")
        .equals("phases.1.services.0.total", "R$ 1.800,00")
        .equals("serviceCount", 2)
        .equals("total", "R$ 2.080,00");

    Ok(())
}

#[laravel::test]
async fn a_stored_background_comes_as_a_short_lived_link(app: Application) -> laravel::Result<()> {
    let _photos = storage::fake(PHOTOS)?;
    create!(TreatmentPlan::factory() {
        background_image_path: "user_ana/patients/maria/treatment-plans/backgrounds/bg_test.jpg",
        public_token: TOKEN,
    })
    .await?;

    app.get(format!("/orcamento/{TOKEN}"))
        .await
        .assert_inertia()
        .satisfies("backgroundUrl", |url: String| {
            url.contains("bg_test.jpg") && !url.starts_with("https://pub-example.r2.dev")
        });

    Ok(())
}

#[laravel::test]
async fn a_background_left_on_the_php_disk_falls_back_to_the_drawing(app: Application) -> laravel::Result<()> {
    create!(TreatmentPlan::factory() {
        background_image_path: "treatment-plans/backgrounds/old.jpg",
        public_token: TOKEN,
    })
    .await?;

    app.get(format!("/orcamento/{TOKEN}"))
        .await
        .assert_inertia()
        .equals("backgroundUrl", Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_plan_of_an_archived_patient_is_not_found(app: Application) -> laravel::Result<()> {
    let archived = Patient::factory().archived().create().await?;
    create!(TreatmentPlan::factory() { patient: &archived, public_token: TOKEN }).await?;

    app.get(format!("/orcamento/{TOKEN}")).await.assert_not_found();

    Ok(())
}
