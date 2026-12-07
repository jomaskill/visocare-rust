//! Rules without a hand-written message still answer in Portuguese, worded as
//! the PHP app's `lang/pt_BR/validation.php` words them.

use app::models::{Patient, PatientContact, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn max_length_uses_the_translated_attribute_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let phone = "9".repeat(51);

    app.post("/patients")
        .acting_as(&user)
        .form([("name", "Ana Souza"), ("phone", phone.as_str()), ("cep", "01001-0000")])
        .await
        .assert_invalid_messages(&[
            ("phone", "O campo telefone não deve conter mais de 50 caracteres."),
            ("cep", "O campo cep não deve conter mais de 9 caracteres."),
        ]);

    Ok(())
}

#[laravel::test]
async fn max_length_on_a_contact_names_the_content(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let contact = create!(PatientContact::factory() { patient: &patient }).await?;
    let body = "a".repeat(2001);

    app.put(format!("/patients/{}/contacts/{}", patient.id, contact.id))
        .acting_as(&user)
        .form([("body", body.as_str())])
        .await
        .assert_invalid_messages(&[("body", "O campo conteúdo não deve conter mais de 2000 caracteres.")]);

    Ok(())
}

#[laravel::test]
async fn max_length_on_the_profile_names_the_field(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let name = "a".repeat(256);

    app.patch("/settings/profile")
        .acting_as(&user)
        .form([("name", name.as_str()), ("title", "Dra. Responsável Técnica")])
        .await
        .assert_invalid_messages(&[
            ("name", "O campo nome não deve conter mais de 255 caracteres."),
            ("title", "O campo título não deve conter mais de 20 caracteres."),
        ]);

    Ok(())
}

#[laravel::test]
async fn a_missing_reset_token_is_required_in_portuguese(app: Application) -> laravel::Result<()> {
    app.post("/reset-password")
        .form([
            ("email", "ana@example.com"),
            ("password", "NovaSenha2026"),
            ("password_confirmation", "NovaSenha2026"),
        ])
        .await
        .assert_invalid_messages(&[("token", "É obrigatória a indicação de um valor para o campo token.")]);

    Ok(())
}

#[laravel::test]
async fn starts_with_lists_the_expected_prefix(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/settings/signature")
        .acting_as(&user)
        .form([("signature_data", "https://example.com/assinatura.png")])
        .await
        .assert_invalid_messages(&[(
            "signature_data",
            "O campo signature data deve começar com um dos seguintes valores: data:image/.",
        )]);

    Ok(())
}

#[laravel::test]
async fn json_rejects_malformed_markers_in_portuguese(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post("/treatment-plans")
        .acting_as(&user)
        .form([
            ("patient_id", patient.id.to_string().as_str()),
            ("title", "Plano Facial"),
            ("markers", "{not json"),
        ])
        .await
        .assert_invalid_messages(&[("markers", "O campo markers deve conter um JSON válido.")]);

    Ok(())
}
