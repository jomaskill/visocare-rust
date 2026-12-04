use app::models::{Patient, ServiceCatalogItem, TreatmentPlan, TreatmentPlanStatus, User};
use app::support::storage::PHOTOS;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

fn create_page(patient: &Patient) -> String {
    format!("/treatment-plans/create?paciente={}", patient.id)
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;

    app.get(create_page(&patient)).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn the_page_opens_for_the_patient_with_the_catalogue(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Costa" }).await?;
    create!(ServiceCatalogItem::factory() { user: &user, name: "Skinbooster", unit: "sessão", default_price: 90_000, sort_order: 2 })
        .await?;
    create!(ServiceCatalogItem::factory() { user: &user, name: "Toxina Botulínica", unit: "região", default_price: 120_000, sort_order: 1 })
        .await?;
    create!(ServiceCatalogItem::factory() { name: "De outra clínica" }).await?;

    app.get(create_page(&patient))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("treatment-plans/Create")
        .equals("patient.name", "Ana Costa")
        .equals("defaultTitle", "Plano de Tratamento - Ana Costa")
        .has_count("catalog", 2)
        .equals("catalog.0.name", "Toxina Botulínica")
        .equals("catalog.0.unit", "região")
        .equals("catalog.0.defaultPrice", 120_000)
        .equals("phaseColors.1.color", "#6F9F93");

    Ok(())
}

#[laravel::test]
async fn another_professionals_or_an_archived_patient_is_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let someone_elses = Patient::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;

    for patient in [&someone_elses, &archived] {
        app.get(create_page(patient)).acting_as(&user).await.assert_not_found();
    }

    app.get("/treatment-plans/create")
        .acting_as(&user)
        .await
        .assert_not_found();

    app.post("/treatment-plans")
        .acting_as(&user)
        .form([
            ("patient_id", someone_elses.id.to_string().as_str()),
            ("title", "Plano"),
        ])
        .await
        .assert_not_found();

    assert_eq!(TreatmentPlan::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn saving_prices_the_plan_from_its_markers_and_opens_the_patient(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let markers = json!([
        { "id": "pin_1", "x": 45.0, "y": 30.0, "label": "Botox", "unit": "unidade", "quantity": 20, "unit_price": 2800, "total": 1, "phase": 1 },
        { "id": "text_1", "type": "text", "x": 60.0, "y": 40.0, "text": "Avaliar simetria", "color": "#8F79A8" },
    ]);

    app.post("/treatment-plans")
        .acting_as(&user)
        .form([
            ("patient_id", patient.id.to_string().as_str()),
            ("title", "Plano Facial 2026"),
            ("markers", markers.to_string().as_str()),
        ])
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let plan = TreatmentPlan::query().first().await?.expect("the plan was saved");

    assert_eq!(plan.patient_id, patient.id);
    assert_eq!(plan.user_id, user.id);
    assert_eq!(plan.title, "Plano Facial 2026");
    assert_eq!(plan.total_price, 56_000);
    assert_eq!(plan.status, TreatmentPlanStatus::Draft);
    assert_eq!(plan.background_image_path, None);
    assert_eq!(plan.public_token, None);
    assert_eq!(plan.markers[0]["type"], "service");
    assert_eq!(plan.markers[0]["total"], 56_000);
    assert_eq!(plan.markers[0]["label_x"], 57.0);
    assert_eq!(plan.markers[1]["type"], "text");
    assert_eq!(plan.markers.as_array().map(Vec::len), Some(2));

    Ok(())
}

#[laravel::test]
async fn a_forged_image_marker_is_dropped(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let forged = json!([{ "id": "forged-1", "type": "image", "src": "data:image/png;base64,iVBORw0KGgo=" }]);

    app.post("/treatment-plans")
        .acting_as(&user)
        .form([
            ("patient_id", patient.id.to_string().as_str()),
            ("title", "Plano Facial 2026"),
            ("markers", forged.to_string().as_str()),
        ])
        .await
        .assert_redirect();

    let plan = TreatmentPlan::query().first().await?.expect("the plan was saved");

    assert_eq!(plan.markers, json!([]));
    assert_eq!(plan.total_price, 0);

    Ok(())
}

#[laravel::test]
async fn the_patient_photo_is_stored_as_the_background(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(PHOTOS)?;
    let user = create!(User::factory() { slug: "dra-ana" }).await?;
    let patient = create!(Patient::factory() { user: &user, slug: "ana-costa" }).await?;

    app.post("/treatment-plans")
        .acting_as(&user)
        .form([
            ("patient_id", patient.id.to_string().as_str()),
            ("title", "Plano Facial 2026"),
        ])
        .attach("background_photo", Attachment::fake_image("paciente.png", 2400, 3200))
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let plan = TreatmentPlan::query().first().await?.expect("the plan was saved");
    let path = plan.background_image_path.expect("a background path");

    assert!(path.starts_with("user_dra-ana/patients/ana-costa/treatment-plans/backgrounds/bg_"));
    assert!(path.ends_with(".jpg"));
    disk.assert_exists(&path).await;

    let jpeg = storage::disk(PHOTOS)?.get(&path).await?;
    let saved = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg).expect("a jpeg");

    assert_eq!((saved.width(), saved.height()), (1600, 2133));

    Ok(())
}

#[laravel::test]
async fn the_title_is_required_and_the_background_must_be_an_image(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post("/treatment-plans")
        .acting_as(&user)
        .form([("patient_id", patient.id.to_string().as_str()), ("title", "")])
        .await
        .assert_invalid_messages(&[("title", "É obrigatória a indicação de um valor para o campo título.")]);

    app.post("/treatment-plans")
        .acting_as(&user)
        .form([("patient_id", patient.id.to_string().as_str()), ("title", "Plano")])
        .attach("background_photo", Attachment::fake("ficha.pdf", 12))
        .await
        .assert_invalid(&["background_photo"]);

    assert_eq!(TreatmentPlan::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_list_offers_only_the_professionals_active_patients(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Patient::factory() { user: &user, name: "Paciente Local" }).await?;
    create!(Patient::factory().archived() { user: &user, name: "Paciente Arquivada" }).await?;
    create!(Patient::factory() { name: "Paciente de Fora" }).await?;

    app.get("/treatment-plans")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("patients", 1)
        .equals("patients.0.name", "Paciente Local");

    Ok(())
}
