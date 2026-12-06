use app::models::{Patient, TreatmentPlan, TreatmentPlanStatus, User};
use app::support::storage::PHOTOS;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const STORED_IMAGE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
const FORGED_IMAGE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAAl21bKAAAAEElEQVR42mNk+A8EDAxIAAAaBgAK/lnh1QAAAABJRU5ErkJggg==";

fn edit_page(plan: &TreatmentPlan) -> String {
    format!("/treatment-plans/{}/edit", plan.id)
}

fn plan_url(plan: &TreatmentPlan) -> String {
    format!("/treatment-plans/{}", plan.id)
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) -> laravel::Result<()> {
    let plan = TreatmentPlan::factory().create().await?;

    app.get(edit_page(&plan)).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn the_page_opens_with_the_plan_and_its_share_link(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Costa" }).await?;
    let plan = create!(TreatmentPlan::factory() {
        patient: &patient,
        user: &user,
        title: "Plano Facial",
        markers: json!([{ "id": "pin_1", "type": "service", "x": 40, "y": 40, "label": "Botox" }]),
        status: TreatmentPlanStatus::Sent,
        public_token: "public-token-123",
    })
    .await?;

    app.get(edit_page(&plan))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("treatment-plans/Edit")
        .equals("patient.name", "Ana Costa")
        .equals("plan.title", "Plano Facial")
        .equals("plan.markers.0.label", "Botox")
        .equals("plan.sent", true)
        .satisfies("plan.publicUrl", |url: String| {
            url.ends_with("/orcamento/public-token-123")
        })
        .equals("plan.backgroundUrl", Value::Null);

    Ok(())
}

#[laravel::test]
async fn an_unshared_draft_has_no_link(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plan = TreatmentPlan::factory().recycle(&user).create().await?;

    app.get(edit_page(&plan))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("plan.sent", false)
        .equals("plan.publicUrl", Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_stored_background_is_offered_from_the_bucket(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let path = "user_dra/patients/ana/treatment-plans/backgrounds/bg_test.jpg";
    let plan = create!(TreatmentPlan::factory().recycle(&user) { background_image_path: path }).await?;
    let legacy = create!(TreatmentPlan::factory().recycle(&user) {
        background_image_path: "treatment-plans/1/bg_legacy.jpg",
    })
    .await?;

    app.get(edit_page(&plan))
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("plan.backgroundUrl", |url: String| url.contains(path));

    app.get(edit_page(&legacy))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("plan.backgroundUrl", Value::Null);

    Ok(())
}

#[laravel::test]
async fn another_professionals_plan_is_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plan = create!(TreatmentPlan::factory() { title: "Plano Alheio" }).await?;

    app.get(edit_page(&plan)).acting_as(&user).await.assert_not_found();

    app.put(plan_url(&plan))
        .acting_as(&user)
        .form([("title", "Invadido")])
        .await
        .assert_not_found();

    assert_eq!(TreatmentPlan::find_or_fail(plan.id).await?.title, "Plano Alheio");

    Ok(())
}

#[laravel::test]
async fn saving_reprices_the_plan_from_its_markers_and_opens_the_patient(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let plan = create!(TreatmentPlan::factory() { patient: &patient, user: &user, total_price: 999 }).await?;
    let markers = json!([
        { "id": "pin_1", "type": "service", "x": -10, "y": 120, "label_x": 130, "label_y": -30, "label": "  Botox terço superior  ", "unit": "unidade", "quantity": 2, "unit_price": 75000, "total": 999999, "phase": 9 },
        { "id": "text_1", "type": "text", "x": 45, "y": 52, "text": "Observação clínica", "color": "#6F9F93" },
        { "id": "bad_1", "type": "shape", "x": 10, "y": 10 },
    ]);

    app.put(plan_url(&plan))
        .acting_as(&user)
        .form([("title", "Plano Revisto"), ("markers", markers.to_string().as_str())])
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let plan = TreatmentPlan::find_or_fail(plan.id).await?;

    assert_eq!(plan.title, "Plano Revisto");
    assert_eq!(plan.total_price, 150_000);
    assert_eq!(plan.markers[0]["x"], 0.0);
    assert_eq!(plan.markers[0]["y"], 100.0);
    assert_eq!(plan.markers[0]["label_x"], 100.0);
    assert_eq!(plan.markers[0]["label_y"], 0.0);
    assert_eq!(plan.markers[0]["phase"], 4);
    assert_eq!(plan.markers[1]["type"], "text");
    assert_eq!(plan.markers.as_array().map(Vec::len), Some(2));

    Ok(())
}

#[laravel::test]
async fn an_image_keeps_only_the_bytes_already_stored_on_the_plan(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plan = create!(TreatmentPlan::factory().recycle(&user) {
        markers: json!([{ "id": "img-42", "type": "image", "src": STORED_IMAGE }]),
    })
    .await?;
    let sent = json!([
        { "id": "img-42", "type": "image", "src": FORGED_IMAGE },
        { "id": "not-a-real-image", "type": "image", "src": FORGED_IMAGE },
    ]);

    app.put(plan_url(&plan))
        .acting_as(&user)
        .form([("title", "Plano"), ("markers", sent.to_string().as_str())])
        .await
        .assert_redirect();

    let plan = TreatmentPlan::find_or_fail(plan.id).await?;

    assert_eq!(
        plan.markers,
        json!([{ "id": "img-42", "type": "image", "src": STORED_IMAGE }])
    );

    Ok(())
}

#[laravel::test]
async fn a_new_photo_replaces_the_old_background(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(PHOTOS)?;
    let user = create!(User::factory() { slug: "dra-ana" }).await?;
    let patient = create!(Patient::factory() { user: &user, slug: "ana-costa" }).await?;
    let old = "user_dra-ana/patients/ana-costa/treatment-plans/backgrounds/bg_old.jpg";
    storage::disk(PHOTOS)?.put(old, b"old".to_vec()).await?;
    let plan = create!(TreatmentPlan::factory() { patient: &patient, user: &user, background_image_path: old }).await?;

    app.put(plan_url(&plan))
        .acting_as(&user)
        .form([("title", "Plano")])
        .attach("background_photo", Attachment::fake_image("paciente.png", 800, 600))
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let path = TreatmentPlan::find_or_fail(plan.id)
        .await?
        .background_image_path
        .expect("a background path");

    assert!(path.starts_with("user_dra-ana/patients/ana-costa/treatment-plans/backgrounds/bg_"));
    assert_ne!(path, old);
    disk.assert_exists(&path).await;
    disk.assert_missing(old).await;

    Ok(())
}

#[laravel::test]
async fn removing_the_background_keeps_a_file_a_copy_still_uses(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let shared = "user_dra/patients/ana/treatment-plans/backgrounds/bg_shared.jpg";
    let only = "user_dra/patients/ana/treatment-plans/backgrounds/bg_only.jpg";
    storage::disk(PHOTOS)?.put(shared, b"shared".to_vec()).await?;
    storage::disk(PHOTOS)?.put(only, b"only".to_vec()).await?;
    let original = create!(TreatmentPlan::factory().recycle(&user) { background_image_path: shared }).await?;
    create!(TreatmentPlan::factory().recycle(&user) { background_image_path: shared }).await?;
    let alone = create!(TreatmentPlan::factory().recycle(&user) { background_image_path: only }).await?;

    for plan in [&original, &alone] {
        app.put(plan_url(plan))
            .acting_as(&user)
            .form([("title", "Plano"), ("remove_background", "1")])
            .await
            .assert_redirect();

        assert_eq!(TreatmentPlan::find_or_fail(plan.id).await?.background_image_path, None);
    }

    disk.assert_exists(shared).await;
    disk.assert_missing(only).await;

    Ok(())
}

#[laravel::test]
async fn saving_without_a_new_photo_keeps_the_background(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let path = "user_dra/patients/ana/treatment-plans/backgrounds/bg_kept.jpg";
    let plan = create!(TreatmentPlan::factory().recycle(&user) { background_image_path: path }).await?;

    app.put(plan_url(&plan))
        .acting_as(&user)
        .form([("title", "Plano"), ("remove_background", "0")])
        .await
        .assert_redirect();

    assert_eq!(
        TreatmentPlan::find_or_fail(plan.id)
            .await?
            .background_image_path
            .as_deref(),
        Some(path)
    );

    Ok(())
}

#[laravel::test]
async fn the_title_is_required_and_the_background_must_be_an_image(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let plan = create!(TreatmentPlan::factory().recycle(&user) { title: "Plano Original" }).await?;

    app.put(plan_url(&plan))
        .acting_as(&user)
        .form([("title", "")])
        .await
        .assert_invalid_messages(&[("title", "É obrigatória a indicação de um valor para o campo título.")]);

    app.put(plan_url(&plan))
        .acting_as(&user)
        .form([("title", "Plano")])
        .attach("background_photo", Attachment::fake("ficha.pdf", 12))
        .await
        .assert_invalid(&["background_photo"]);

    assert_eq!(TreatmentPlan::find_or_fail(plan.id).await?.title, "Plano Original");

    Ok(())
}

#[laravel::test]
async fn the_list_offers_the_public_link_of_shared_plans_only(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    create!(TreatmentPlan::factory() { patient: &patient, user: &user, title: "A Compartilhado", public_token: "public-token-123" })
        .await?;
    create!(TreatmentPlan::factory() { patient: &patient, user: &user, title: "B Rascunho" }).await?;

    app.get("/treatment-plans?busca=Compartilhado")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("plans.data", 1)
        .satisfies("plans.data.0.publicUrl", |url: String| {
            url.ends_with("/orcamento/public-token-123")
        });

    app.get("/treatment-plans?busca=Rascunho")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("plans.data", 1)
        .equals("plans.data.0.publicUrl", Value::Null);

    Ok(())
}
