use app::models::{Patient, PatientFollowUpStatus, User};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;
use serde_json::json;

#[laravel::test]
async fn a_professional_registers_a_patient(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let response = app
        .post("/patients")
        .acting_as(&user)
        .from("/patients")
        .form([
            ("name", "José Silva"),
            ("phone", "(31) 99999-0001"),
            ("cpf", "529.982.247-25"),
            ("birth_date", "1990-05-17"),
            ("cep", "01001-000"),
            ("logradouro", "Praça da Sé"),
            ("numero", "100"),
            ("complemento", ""),
            ("bairro", "Sé"),
            ("cidade", "São Paulo"),
            ("uf", "SP"),
            ("notes", "Alergia a lidocaína"),
        ])
        .await;

    let patient = Patient::query()
        .filter(Patient::for_user(&user))
        .first()
        .await?
        .expect("the patient was created");

    response.assert_redirect_to(format!("/patients/{}", patient.id));
    assert_eq!(patient.name, "José Silva");
    assert_eq!(patient.slug.as_deref(), Some("jose-silva"));
    assert_eq!(patient.birth_date, Some(civil::date(1990, 5, 17)));
    assert_eq!(patient.complemento, None);
    assert_eq!(patient.uf.as_deref(), Some("SP"));
    assert_eq!(patient.follow_up_status, PatientFollowUpStatus::AContatar);
    assert!(patient.can_be_challenged());

    Ok(())
}

#[laravel::test]
async fn only_the_name_is_required(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/patients")
        .acting_as(&user)
        .form([("name", "Ana Souza")])
        .await
        .assert_redirect();

    assert_eq!(Patient::query().filter(Patient::for_user(&user)).count().await?, 1);

    app.post("/patients")
        .acting_as(&user)
        .form([("name", "")])
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn a_repeated_name_gets_its_own_slug(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Patient::factory() { user: &user, name: "Ana Souza", slug: "ana-souza" }).await?;

    app.post("/patients")
        .acting_as(&user)
        .form([("name", "Ana Souza")])
        .await
        .assert_redirect();

    let slugs: Vec<_> = Patient::query()
        .filter(Patient::for_user(&user))
        .order_by(Patient::id)
        .get()
        .await?
        .into_iter()
        .filter_map(|patient| patient.slug)
        .collect();

    assert_eq!(slugs, ["ana-souza", "ana-souza-2"]);

    Ok(())
}

#[laravel::test]
async fn identity_fields_are_checked(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/patients")
        .acting_as(&user)
        .form([
            ("name", "Ana Souza"),
            ("cpf", "111.111.111-11"),
            ("birth_date", "2999-01-01"),
            ("uf", "XX"),
        ])
        .await
        .assert_invalid(&["cpf", "birth_date", "uf"]);

    app.post("/patients")
        .acting_as(&user)
        .form([("name", "Ana Souza"), ("birth_date", "1850-01-01")])
        .await
        .assert_invalid(&["birth_date"]);

    assert_eq!(Patient::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn guests_cannot_register_patients(app: Application) {
    app.post("/patients")
        .form([("name", "Ana Souza")])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn a_cep_fills_in_the_address(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let _http = client::fake().with(
        "viacep.com.br/ws/01001000/json/",
        json!({ "logradouro": "Praça da Sé", "bairro": "Sé", "localidade": "São Paulo", "uf": "SP" }),
    );

    app.get("/cep/01001-000")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!({
            "address": { "logradouro": "Praça da Sé", "bairro": "Sé", "cidade": "São Paulo", "uf": "SP" },
            "error": null,
        }));

    Ok(())
}

#[laravel::test]
async fn an_unknown_or_unreachable_cep_explains_itself(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let _http = client::fake()
        .with("viacep.com.br/ws/99999999/json/", json!({ "erro": true }))
        .with("viacep.com.br/ws/88888888/json/", 503);

    app.get("/cep/99999999").acting_as(&user).await.assert_json(json!({
        "address": null,
        "error": "CEP não encontrado. Confira o número ou preencha o endereço manualmente.",
    }));

    app.get("/cep/88888888").acting_as(&user).await.assert_json(json!({
        "address": null,
        "error": "Não foi possível buscar o endereço agora. Preencha manualmente.",
    }));

    Ok(())
}

#[laravel::test]
async fn a_cep_still_being_typed_is_not_looked_up(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let http = client::fake();

    app.get("/cep/0100")
        .acting_as(&user)
        .await
        .assert_json(json!({ "address": null, "error": null }));

    http.assert_sent_count(0);

    Ok(())
}
