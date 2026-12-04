use app::models::{Patient, PhotoLabel, Procedure, ProcedureCategory, ProcedurePhoto, User};
use app::support::storage::PHOTOS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil;

async fn documented(patient: &Patient, title: &str, labels: &[PhotoLabel]) -> laravel::Result<Procedure> {
    let procedure = create!(Procedure::factory() {
        patient: patient,
        title: title,
        category: ProcedureCategory::LipsFilling,
    })
    .await?;

    for label in labels {
        create!(ProcedurePhoto::factory() { procedure: &procedure, label: *label }).await?;
    }

    Ok(procedure)
}

#[laravel::test]
async fn guests_cannot_see_the_gallery(app: Application) {
    app.get("/gallery").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn only_the_professionals_active_patients_are_listed(app: Application) -> laravel::Result<()> {
    let _photos = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Paciente Local" }).await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;
    let someone_elses = Patient::factory().create().await?;

    documented(&patient, "Procedimento Incompleto", &[PhotoLabel::Before]).await?;
    documented(&archived, "Procedimento Arquivado", &PhotoLabel::ALL).await?;
    documented(&someone_elses, "Procedimento de Fora", &PhotoLabel::ALL).await?;

    app.get("/gallery")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("gallery/Index")
        .has_count("procedures", 1)
        .equals("procedures.0.title", "Procedimento Incompleto")
        .equals("procedures.0.patientName", "Paciente Local")
        .equals("procedures.0.patientInitial", "P")
        .equals("procedures.0.status", "partial")
        .equals("procedures.0.statusLabel", "Parcial")
        .equals("summary.total", 1);

    Ok(())
}

#[laravel::test]
async fn before_and_after_complete_the_documentation(app: Application) -> laravel::Result<()> {
    let _photos = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    documented(
        &patient,
        "Documentação Mínima",
        &[PhotoLabel::Before, PhotoLabel::After],
    )
    .await?;

    app.get("/gallery")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("procedures.0.status", "complete")
        .equals("procedures.0.statusLabel", "Completo")
        .equals("procedures.0.filledSlots", 2)
        .equals("procedures.0.requiredSlots", 2)
        .has_count("procedures.0.slots", 3)
        .equals("procedures.0.slots.0.label", "antes")
        .equals("procedures.0.slots.1.label", "marcacao")
        .equals("procedures.0.slots.1.required", false)
        .equals("procedures.0.slots.1.photoUrl", serde_json::Value::Null)
        .equals("procedures.0.slots.2.label", "depois");

    Ok(())
}

#[laravel::test]
async fn only_botulinum_toxin_has_a_fifteen_day_return_slot(app: Application) -> laravel::Result<()> {
    let _photos = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
        procedure_date: civil::date(2026, 3, 1),
    })
    .await?;
    let lips = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::LipsFilling,
        procedure_date: civil::date(2026, 2, 1),
    })
    .await?;
    create!(ProcedurePhoto::factory() { procedure: &lips, label: PhotoLabel::FollowUp15Days }).await?;

    app.get("/gallery")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("procedures.0.slots", 4)
        .equals("procedures.0.slots.3.label", "retorno_15d")
        .has_count("procedures.1.slots", 3)
        .has_count("procedures.1.photos", 0)
        .equals("procedures.1.status", "empty");

    Ok(())
}

#[laravel::test]
async fn pending_documentation_comes_first_and_can_be_filtered(app: Application) -> laravel::Result<()> {
    let _photos = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    documented(
        &patient,
        "Procedimento Completo",
        &[PhotoLabel::Before, PhotoLabel::After],
    )
    .await?;
    documented(&patient, "Procedimento Sem Fotos", &[]).await?;

    app.get("/gallery")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("procedures.0.title", "Procedimento Sem Fotos")
        .equals("procedures.1.title", "Procedimento Completo")
        .equals("summary.pending", 1)
        .equals("summary.complete", 1)
        .equals("summary.empty", 1);

    app.get("/gallery?filtro=complete")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("procedures", 1)
        .equals("procedures.0.title", "Procedimento Completo")
        .equals("filters.filter", "complete")
        .equals("summary.total", 2);

    app.get("/gallery?filtro=pending")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("procedures", 1)
        .equals("procedures.0.title", "Procedimento Sem Fotos");

    Ok(())
}

#[laravel::test]
async fn the_search_matches_patient_name_or_procedure_title(app: Application) -> laravel::Result<()> {
    let _photos = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let ana = create!(Patient::factory() { user: &user, name: "Ana Martins" }).await?;
    let bia = create!(Patient::factory() { user: &user, name: "Bia Costa" }).await?;
    documented(&ana, "Bioestimulador facial", &[]).await?;
    documented(&bia, "Preenchimento labial", &[]).await?;

    for (term, expected) in [("Ana", "Ana Martins"), ("labial", "Bia Costa")] {
        app.get(format!("/gallery?busca={term}"))
            .acting_as(&user)
            .await
            .assert_inertia()
            .has_count("procedures", 1)
            .equals("procedures.0.patientName", expected)
            .equals("filters.search", term);
    }

    Ok(())
}

#[laravel::test]
async fn photos_come_as_short_lived_links_in_label_order(app: Application) -> laravel::Result<()> {
    let _photos = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = documented(&patient, "Lábios", &[]).await?;
    create!(ProcedurePhoto::factory() {
        procedure: &procedure,
        label: PhotoLabel::After,
        storage_path: "user_1/patients/ana/procedures/After_Proc_1/depois_20260310_130509.jpg",
    })
    .await?;
    create!(ProcedurePhoto::factory() {
        procedure: &procedure,
        label: PhotoLabel::Before,
        storage_path: "user_1/patients/ana/procedures/Before_Proc_1/antes_20260310_130000.jpg",
    })
    .await?;

    app.get("/gallery")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("procedures.0.photos", 2)
        .equals("procedures.0.photos.0.label", "antes")
        .equals("procedures.0.photos.0.name", "Antes")
        .equals("procedures.0.photos.1.label", "depois")
        .satisfies("procedures.0.photos.1.url", |url: String| {
            url.contains("depois_20260310_130509.jpg") && !url.starts_with("https://pub-example.r2.dev")
        })
        .satisfies("procedures.0.slots.0.photoUrl", |url: String| {
            url.contains("antes_20260310_130000.jpg")
        });

    Ok(())
}
