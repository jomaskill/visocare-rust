use app::models::{Patient, Procedure, User};
use app::support::face_markers::{LEGACY_IMAGE_ID, legacy_image};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// A real 1x1 PNG.
const LEGACY_RASTER: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

/// A second, distinct PNG, to prove a forged `src` never wins over the server's own bytes.
const FORGED_RASTER: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAAl21bKAAAAEElEQVR42mNk+A8EDAxIAAAaBgAK/lnh1QAAAABJRU5ErkJggg==";

fn arrow() -> Value {
    json!({ "id": "a1", "type": "arrow", "x1": 10, "y1": 20, "x2": 50, "y2": 60, "color": "#4a90d9", "width": 2 })
}

fn normalized_arrow() -> Value {
    json!({ "id": "a1", "type": "arrow", "x1": 10.0, "y1": 20.0, "x2": 50.0, "y2": 60.0, "color": "#4A90D9", "width": 2 })
}

async fn only_procedure_of(patient: &Patient) -> laravel::Result<Procedure> {
    let mut procedures = Procedure::query()
        .filter(Procedure::patient_id.eq(patient.id))
        .get()
        .await?;

    assert_eq!(procedures.len(), 1);

    Ok(procedures.remove(0))
}

async fn save_marking(
    app: &Application,
    user: &User,
    procedure: &Procedure,
    markers: Value,
) -> laravel::Result<Procedure> {
    app.put(format!(
        "/patients/{}/procedures/{}",
        procedure.patient_id, procedure.id
    ))
    .acting_as(user)
    .form([
        ("title", procedure.title.clone()),
        ("category", procedure.category.value().to_string()),
        ("procedure_date", procedure.procedure_date.to_string()),
        ("markers", markers.to_string()),
    ])
    .await
    .assert_redirect_to(format!("/patients/{}", procedure.patient_id));

    Procedure::find_or_fail(procedure.id).await
}

#[laravel::test]
async fn the_new_procedure_pad_gets_the_procedure_inks(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.get(format!("/patients/{}/procedures/create", patient.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("procedures/Create")
        .equals("inks", json!(["#1a1a1a", "#C18080", "#4a90d9", "#27ae60"]));

    Ok(())
}

#[laravel::test]
async fn a_new_procedure_stores_its_marking_in_order_and_cleaned(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let markers = json!([
        { "id": "b1", "type": "badge", "x": 30, "y": 40 },
        { "id": "e1", "type": "ellipse", "x1": 10, "y1": 10, "x2": 50, "y2": 50, "color": "#27ae60", "width": 2 },
        { "id": "ghost", "type": "image", "src": FORGED_RASTER },
    ]);

    app.post(format!("/patients/{}/procedures", patient.id))
        .acting_as(&user)
        .form([
            ("title", "Botox Frontal 20U"),
            ("category", "toxina_botulinica"),
            ("procedure_date", "2026-04-14"),
            ("markers", &markers.to_string()),
        ])
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let procedure = only_procedure_of(&patient).await?;

    assert_eq!(
        procedure.markers,
        Some(json!([
            { "id": "b1", "type": "badge", "x": 30.0, "y": 40.0 },
            { "id": "e1", "type": "ellipse", "x1": 10.0, "y1": 10.0, "x2": 50.0, "y2": 50.0, "color": "#27AE60", "width": 2 },
        ]))
    );
    assert_eq!(procedure.face_drawing_data, None);

    Ok(())
}

#[laravel::test]
async fn a_new_procedure_without_a_marking_leaves_markers_null(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(format!("/patients/{}/procedures", patient.id))
        .acting_as(&user)
        .form([("category", "toxina_botulinica"), ("procedure_date", "2026-04-14")])
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    assert_eq!(only_procedure_of(&patient).await?.markers, None);

    Ok(())
}

#[laravel::test]
async fn a_marking_that_is_not_json_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(format!("/patients/{}/procedures", patient.id))
        .acting_as(&user)
        .form([
            ("category", "toxina_botulinica"),
            ("procedure_date", "2026-04-14"),
            ("markers", "[{"),
        ])
        .await
        .assert_invalid(&["markers"]);

    Ok(())
}

#[laravel::test]
async fn an_unmigrated_procedure_mounts_its_old_raster_and_keeps_the_server_bytes(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient, face_drawing_data: LEGACY_RASTER }).await?;

    app.get(format!("/patients/{}/procedures/{}/edit", patient.id, procedure.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("procedures/Edit")
        .equals("markers", json!([legacy_image(LEGACY_RASTER)]))
        .has_count("inks", 4);

    let saved = save_marking(
        &app,
        &user,
        &procedure,
        json!([{ "id": LEGACY_IMAGE_ID, "type": "image" }, arrow()]),
    )
    .await?;

    assert_eq!(
        saved.markers,
        Some(json!([legacy_image(LEGACY_RASTER), normalized_arrow()]))
    );
    assert_eq!(saved.face_drawing_data.as_deref(), Some(LEGACY_RASTER));

    Ok(())
}

#[laravel::test]
async fn a_forged_image_is_dropped_and_a_forged_src_on_the_legacy_id_ignored(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient, face_drawing_data: LEGACY_RASTER }).await?;

    let saved = save_marking(
        &app,
        &user,
        &procedure,
        json!([
            { "id": "not-a-real-image", "type": "image", "src": FORGED_RASTER },
            { "id": LEGACY_IMAGE_ID, "type": "image", "src": FORGED_RASTER },
        ]),
    )
    .await?;

    assert_eq!(saved.markers, Some(json!([legacy_image(LEGACY_RASTER)])));

    Ok(())
}

#[laravel::test]
async fn a_migrated_procedure_keeps_its_own_stored_image(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let stored = json!({ "id": "img-42", "type": "image", "src": LEGACY_RASTER });
    let procedure = create!(Procedure::factory() { patient: &patient, markers: json!([stored.clone()]) }).await?;

    let saved = save_marking(
        &app,
        &user,
        &procedure,
        json!([{ "id": "img-42", "type": "image", "src": FORGED_RASTER }]),
    )
    .await?;

    assert_eq!(saved.markers, Some(json!([stored])));

    Ok(())
}

#[laravel::test]
async fn clearing_the_pad_stores_an_empty_list_and_leaves_the_raster(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        face_drawing_data: LEGACY_RASTER,
        markers: json!([legacy_image(LEGACY_RASTER)]),
    })
    .await?;

    let saved = save_marking(&app, &user, &procedure, json!([])).await?;

    assert_eq!(saved.markers, Some(json!([])));
    assert_eq!(saved.face_drawing_data.as_deref(), Some(LEGACY_RASTER));

    Ok(())
}

#[laravel::test]
async fn saving_without_a_marking_keeps_the_stored_one(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient, markers: json!([normalized_arrow()]) }).await?;

    app.put(format!("/patients/{}/procedures/{}", patient.id, procedure.id))
        .acting_as(&user)
        .form([
            ("title", "Toxina"),
            ("category", "toxina_botulinica"),
            ("procedure_date", "2026-04-14"),
        ])
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    assert_eq!(
        Procedure::find_or_fail(procedure.id).await?.markers,
        Some(json!([normalized_arrow()]))
    );

    Ok(())
}
