use app::models::{Patient, PaymentMethod, PhotoLabel, Procedure, ProcedureCategory, ProcedurePhoto, User};
use app::support::storage::PHOTOS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil;
use serde_json::Value;

#[laravel::test]
async fn a_professional_opens_their_patients_record(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().with_contract_data() {
        user: &user,
        name: "ana Souza",
        phone: "(31) 99999-0001",
        notes: "Alergia a lidocaína",
    })
    .await?;

    app.get(format!("/patients/{}", patient.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("patients/Show")
        .equals("patient.name", "ana Souza")
        .equals("patient.initial", "A")
        .equals("patient.cpf", "529.982.247-25")
        .equals(
            "patient.address",
            "Rua das Flores, 123, Apto 4 — Centro, São Paulo/SP, CEP 01001-000",
        )
        .equals("patient.notes", "Alergia a lidocaína")
        .equals(
            "patient.whatsappUrl",
            "https://wa.me/5531999990001?text=Ol%C3%A1%21%20Tudo%20bem%3F%20Podemos%20conversar%3F",
        )
        .has_count("procedures", 0);

    Ok(())
}

#[laravel::test]
async fn the_timeline_lists_procedures_newest_first(app: Application) -> laravel::Result<()> {
    let _photos = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    create!(Procedure::factory() {
        patient: &patient,
        title: "Primeira aplicação",
        procedure_date: civil::date(2025, 11, 3),
    })
    .await?;
    let latest = create!(Procedure::factory().paid(45_000, PaymentMethod::Pix) {
        patient: &patient,
        title: "Retoque",
        category: ProcedureCategory::BotulinumToxin,
        description: "Testa e glabela",
        procedure_date: civil::date(2026, 3, 12),
    })
    .await?;
    create!(ProcedurePhoto::factory() { procedure: &latest, label: PhotoLabel::Before }).await?;
    create!(ProcedurePhoto::factory() { procedure: &latest, label: PhotoLabel::Before }).await?;
    create!(ProcedurePhoto::factory() { procedure: &latest, label: PhotoLabel::After }).await?;
    Procedure::factory().create().await?;

    app.get(format!("/patients/{}", patient.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("procedures", 2)
        .equals("procedures.0.title", "Retoque")
        .equals("procedures.0.category", "toxina_botulinica")
        .equals("procedures.0.categoryLabel", "Toxina Botulínica")
        .equals("procedures.0.price", "R$ 450,00")
        .equals("procedures.0.date", "12 de março de 2026")
        .equals("procedures.0.description", "Testa e glabela")
        .has_count("procedures.0.photos", 2)
        .equals("procedures.0.photos.0.label", "antes")
        .equals("procedures.0.photos.0.count", 2)
        .equals("procedures.0.photos.1.name", "Depois")
        .equals("procedures.1.title", "Primeira aplicação")
        .equals("procedures.1.price", Value::Null)
        .has_count("procedures.1.photos", 0);

    Ok(())
}

#[laravel::test]
async fn each_procedure_brings_its_photos_for_the_gallery(app: Application) -> laravel::Result<()> {
    let _photos = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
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

    app.get(format!("/patients/{}", patient.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("procedures.0.gallery", 2)
        .equals("procedures.0.gallery.0.label", "depois")
        .equals("procedures.0.gallery.0.name", "Depois")
        .equals("procedures.0.gallery.1.label", "antes")
        .satisfies("procedures.0.gallery.0.url", |url: String| {
            url.contains("depois_20260310_130509.jpg")
        });

    Ok(())
}

#[laravel::test]
async fn another_professionals_or_archived_patients_are_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let someone_elses = Patient::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;

    for patient in [someone_elses, archived] {
        app.get(format!("/patients/{}", patient.id))
            .acting_as(&user)
            .await
            .assert_not_found();
    }

    app.get("/patients/999999").acting_as(&user).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;

    app.get(format!("/patients/{}", patient.id))
        .await
        .assert_redirect_to("/login");

    Ok(())
}
