use app::http::handlers::waitlist;
use app::models::Lead;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_landing_page_renders(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Landing")
        .has("professions")
        .has("formToken");
}

#[laravel::test]
async fn the_privacy_page_renders(app: Application) {
    app.get("/privacidade")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Privacy")
        .equals("version", "2026-09");
}

#[laravel::test]
async fn a_visitor_joins_the_waitlist(app: Application) {
    let token = waitlist::form_token().unwrap();

    app.travel(5.seconds());

    app.post("/lista-de-espera")
        .form([
            ("name", "Ana Costa"),
            ("whatsapp", "(31) 99999-8888"),
            ("email", "Ana@Exemplo.com.br"),
            ("profession", "dentista"),
            ("consent", "1"),
            ("t", &token),
        ])
        .await
        .assert_redirect_to("/#lista-de-espera");

    app.assert_database_has(
        "leads",
        json!({
            "name": "Ana Costa",
            "whatsapp": "5531999998888",
            "email": "ana@exemplo.com.br",
            "profession": "dentista",
            "status": "novo",
            "consent_version": "2026-09",
        }),
    )
    .await;
}

#[laravel::test]
async fn a_malformed_whatsapp_is_rejected(app: Application) {
    let token = waitlist::form_token().unwrap();

    app.travel(5.seconds());

    app.post("/lista-de-espera")
        .form([
            ("name", "Ana Costa"),
            ("whatsapp", "31 9999"),
            ("email", "ana@exemplo.com.br"),
            ("profession", "dentista"),
            ("consent", "1"),
            ("t", &token),
        ])
        .await
        .assert_invalid(&["whatsapp"]);

    app.assert_database_empty("leads").await;
}

#[laravel::test]
async fn the_consent_checkbox_is_required(app: Application) {
    let token = waitlist::form_token().unwrap();

    app.travel(5.seconds());

    app.post("/lista-de-espera")
        .form([
            ("name", "Ana Costa"),
            ("whatsapp", "(31) 99999-8888"),
            ("email", "ana@exemplo.com.br"),
            ("profession", "dentista"),
            ("t", &token),
        ])
        .await
        .assert_invalid(&["consent"]);

    app.assert_database_empty("leads").await;
}

#[laravel::test]
async fn a_filled_honeypot_looks_like_a_signup_but_stores_nothing(app: Application) {
    let token = waitlist::form_token().unwrap();

    app.travel(5.seconds());

    app.post("/lista-de-espera")
        .form([
            ("name", "Ana Costa"),
            ("whatsapp", "(31) 99999-8888"),
            ("email", "ana@exemplo.com.br"),
            ("profession", "dentista"),
            ("consent", "1"),
            ("website", "https://spam.example"),
            ("t", &token),
        ])
        .await
        .assert_redirect_to("/#lista-de-espera");

    app.assert_database_empty("leads").await;
}

#[laravel::test]
async fn a_submission_made_too_fast_stores_nothing(app: Application) {
    let token = waitlist::form_token().unwrap();

    app.post("/lista-de-espera")
        .form([
            ("name", "Ana Costa"),
            ("whatsapp", "(31) 99999-8888"),
            ("email", "ana@exemplo.com.br"),
            ("profession", "dentista"),
            ("consent", "1"),
            ("t", &token),
        ])
        .await
        .assert_redirect_to("/#lista-de-espera");

    app.assert_database_empty("leads").await;
}

#[laravel::test]
async fn an_address_already_on_the_list_is_never_stored_twice(app: Application) -> laravel::Result<()> {
    create!(Lead::factory() {
        email: "ana@exemplo.com.br",
        whatsapp: "5531999998888",
    })
    .await?;

    let token = waitlist::form_token().unwrap();

    app.travel(5.seconds());

    app.post("/lista-de-espera")
        .form([
            ("name", "Outra Pessoa"),
            ("whatsapp", "(31) 98888-7777"),
            ("email", "ana@exemplo.com.br"),
            ("profession", "biomedico"),
            ("consent", "1"),
            ("t", &token),
        ])
        .await
        .assert_redirect_to("/#lista-de-espera");

    app.assert_database_count("leads", 1).await;

    Ok(())
}

#[laravel::test]
async fn an_expired_waitlist_form_goes_back_to_the_form_with_a_notice(app: Application) {
    app.post("/lista-de-espera")
        .header("sec-fetch-site", "cross-site")
        .form([("name", "Ana Costa"), ("email", "ana@exemplo.com.br"), ("consent", "1")])
        .await
        .assert_status(303)
        .assert_redirect_to("/#lista-de-espera")
        .assert_invalid_messages(&[(
            "waitlist",
            "A página ficou aberta por muito tempo. Confira os dados e envie de novo.",
        )]);

    app.assert_database_empty("leads").await;
}

#[laravel::test]
async fn other_routes_keep_the_token_mismatch_error(app: Application) {
    app.post("/login")
        .header("sec-fetch-site", "cross-site")
        .form([("email", "ana@exemplo.com.br"), ("password", "secret")])
        .await
        .assert_forbidden()
        .assert_header("x-csrf-error", "token-mismatch");
}
