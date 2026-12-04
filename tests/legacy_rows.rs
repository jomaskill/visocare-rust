use app::models::{Patient, PatientContact, Procedure, ProcedurePhoto, ProcedureReturn, User};
use app::support::storage::PHOTOS;
use laravel::db::{self, values};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

/// The PHP app's `timestamps()` columns are nullable, and production has rows
/// that never had them filled in.
async fn forget_timestamps(tables: &[&str]) -> laravel::Result<()> {
    for table in tables {
        db::table(*table)
            .update(values! { created_at: db::raw!("null"), updated_at: db::raw!("null") })
            .await?;
    }

    Ok(())
}

#[laravel::test]
async fn rows_without_timestamps_still_open(app: Application) -> laravel::Result<()> {
    let _photos = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Souza" }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    create!(ProcedurePhoto::factory() { procedure: &procedure }).await?;
    create!(ProcedureReturn::factory() { procedure: &procedure }).await?;
    create!(PatientContact::factory() { patient: &patient }).await?;

    forget_timestamps(&[
        "users",
        "patients",
        "patient_contacts",
        "procedures",
        "procedure_photos",
        "procedure_returns",
    ])
    .await?;

    let user = User::find_or_fail(user.id).await?;

    app.get("/patients")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("patients.data.0.name", "Ana Souza");

    app.get(format!("/patients/{}", patient.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("procedures", 1)
        .has_count("contacts", 1)
        .equals("contacts.0.loggedAt", serde_json::Value::Null);

    Ok(())
}
