use app::models::{Patient, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

#[laravel::test]
async fn the_patient_page_carries_the_form_values(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() { user: &user, notes: None::<String> }).await?;

    app.get(format!("/patients/{}", patient.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("details.cpf", "529.982.247-25")
        .equals("details.birth_date", "1990-05-17")
        .equals("details.uf", "SP")
        .equals("details.notes", "");

    Ok(())
}

#[laravel::test]
async fn a_professional_edits_a_patients_details(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient =
        create!(Patient::factory().with_address() { user: &user, name: "Ana Souza", slug: "ana-souza" }).await?;

    app.put(format!("/patients/{}", patient.id))
        .acting_as(&user)
        .from(&format!("/patients/{}", patient.id))
        .form([
            ("name", "Ana Souza Lima"),
            ("phone", "(31) 98888-0002"),
            ("cpf", "529.982.247-25"),
            ("birth_date", "1990-05-17"),
            ("cep", "30130-010"),
            ("logradouro", "Avenida Afonso Pena"),
            ("numero", "1000"),
            ("complemento", ""),
            ("bairro", "Centro"),
            ("cidade", "Belo Horizonte"),
            ("uf", "MG"),
            ("notes", ""),
        ])
        .await
        .assert_redirect_back_without_errors();

    let patient = Patient::find_or_fail(patient.id).await?;

    assert_eq!(patient.name, "Ana Souza Lima");
    assert_eq!(patient.slug.as_deref(), Some("ana-souza"));
    assert_eq!(patient.phone.as_deref(), Some("(31) 98888-0002"));
    assert_eq!(patient.birth_date, Some(civil::date(1990, 5, 17)));
    assert_eq!(patient.complemento, None);
    assert_eq!(patient.cidade.as_deref(), Some("Belo Horizonte"));
    assert_eq!(patient.uf.as_deref(), Some("MG"));
    assert_eq!(patient.notes, None);

    Ok(())
}

#[laravel::test]
async fn edits_are_checked_like_a_new_patient(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Souza" }).await?;

    app.put(format!("/patients/{}", patient.id))
        .acting_as(&user)
        .form([("name", ""), ("cpf", "111.111.111-11"), ("uf", "XX")])
        .await
        .assert_invalid(&["name", "cpf", "uf"]);

    app.put(format!("/patients/{}", patient.id))
        .acting_as(&user)
        .form([("name", "Ana Souza"), ("birth_date", "1850-01-01")])
        .await
        .assert_invalid(&["birth_date"]);

    assert_eq!(Patient::find_or_fail(patient.id).await?.name, "Ana Souza");

    Ok(())
}

#[laravel::test]
async fn another_professionals_or_archived_patients_cannot_be_edited(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let someone_elses = Patient::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;

    for patient in [&someone_elses, &archived] {
        app.put(format!("/patients/{}", patient.id))
            .acting_as(&user)
            .form([("name", "Invasor")])
            .await
            .assert_not_found();

        assert_ne!(Patient::find_or_fail(patient.id).await?.name, "Invasor");
    }

    Ok(())
}
