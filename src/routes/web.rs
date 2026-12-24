use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitUploads, Throttle, Timeout};
use laravel::prelude::*;

use crate::http::handlers::treatment_plans;
use crate::http::handlers::{
    cep, dashboard, email_verification, email_verification_notification, landing, password_reset, password_reset_link,
    patients, privacy, session, settings, waitlist,
};

pub fn routes(route: &mut Router) {
    route.get("/", landing::show);
    route.get("/privacidade", privacy::show);
    route
        .get("/verificar/{code}", crate::http::handlers::signature_verification::show)
        .middleware(Throttle::per_minute(20).bucket("signature-verification"));
    route
        .get(
            "/assinar/documentos/{signature_event}/baixar",
            crate::http::handlers::signature_documents::show,
        )
        .middleware(laravel::http::middleware::ValidateSignature)
        .middleware(Throttle::per_minute(10).bucket("signed-document-download"));

    route
        .post("/lista-de-espera", waitlist::store)
        .middleware(Throttle::per_minute(10).bucket("waitlist"));

    route.get(
        "/orcamento/{token}",
        crate::http::handlers::treatment_plans::public_view::show,
    );
    route
        .post(
            "/orcamento/{token}/abertura",
            crate::http::handlers::treatment_plans::public_view::openings::store,
        )
        .middleware(Throttle::per_minute(30).bucket("quote"));
    route
        .post(
            "/orcamento/{token}/aceite",
            crate::http::handlers::treatment_plans::public_view::acceptance::store,
        )
        .middleware(Throttle::per_minute(30).bucket("quote"));

    route.get("/quanto-custa/{slug}", crate::http::handlers::price_page::show);
    route
        .post(
            "/quanto-custa/{slug}/avaliacao",
            crate::http::handlers::price_page::evaluation_requests::store,
        )
        .middleware(Throttle::per_minute(10).bucket("evaluation-request"));

    route
        .get("/meu-resultado/{token}", crate::http::handlers::result_page::show)
        .middleware(Throttle::per_minute(30).bucket("result-page"));
    route
        .post(
            "/meu-resultado/{token}/identidade",
            crate::http::handlers::result_page::identity::store,
        )
        .middleware(Throttle::per_minute(30).bucket("result-page"));
    route
        .post(
            "/meu-resultado/{token}/retornos",
            crate::http::handlers::result_page::return_requests::store,
        )
        .middleware(Throttle::per_minute(30).bucket("result-page"));

    route
        .get(
            "/assinar/{document_type}/{model_id}",
            crate::http::handlers::public_signing::show,
        )
        .middleware(laravel::http::middleware::ValidateSignature)
        .middleware(Throttle::per_minute(30).bucket("public-sign"));
    route
        .post(
            "/assinar/{document_type}/{model_id}/identidade",
            crate::http::handlers::public_signing::identity::store,
        )
        .middleware(laravel::http::middleware::ValidateSignature)
        .middleware(Throttle::per_minute(30).bucket("public-sign"));
    route
        .post(
            "/assinar/{document_type}/{model_id}/responsavel",
            crate::http::handlers::public_signing::guardian::store,
        )
        .middleware(laravel::http::middleware::ValidateSignature)
        .middleware(Throttle::per_minute(30).bucket("public-sign"));
    route
        .post(
            "/assinar/{document_type}/{model_id}/respostas",
            crate::http::handlers::public_signing::answers::store,
        )
        .middleware(laravel::http::middleware::ValidateSignature)
        .middleware(Throttle::per_minute(30).bucket("public-sign"));
    route
        .post(
            "/assinar/{document_type}/{model_id}/assinatura",
            crate::http::handlers::public_signing::signature::store,
        )
        .middleware(laravel::http::middleware::ValidateSignature)
        .middleware(Throttle::per_minute(30).bucket("public-sign"));

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", session::create);
        route.post("/login", session::store);
        route.get(
            "/two-factor-challenge",
            crate::http::handlers::two_factor_challenge::create,
        );
        route.post(
            "/two-factor-challenge",
            crate::http::handlers::two_factor_challenge::store,
        );

        route.get("/forgot-password", password_reset_link::create);
        route
            .post("/forgot-password", password_reset_link::store)
            .middleware(Throttle::per_minute(6).bucket("password-reset"));
        route.get("/reset-password/{token}", password_reset::edit);
        route.post("/reset-password", password_reset::update);
    });

    route
        .get("/auth/google/redirect", crate::http::handlers::google_oauth::create)
        .middleware(RedirectIfAuthenticated)
        .middleware(Throttle::per_minute(10).bucket("google-oauth"));
    route
        .get("/auth/google/callback", crate::http::handlers::google_oauth::store)
        .middleware(Throttle::per_minute(10).bucket("google-oauth"));

    // Google posts here with no CSRF token; the channel token in its headers
    // is what authenticates the ping.
    route
        .post(
            "/webhooks/google-calendar",
            crate::http::handlers::google_calendar_webhook::store,
        )
        .without_middleware::<laravel::http::middleware::PreventRequestForgery>()
        .middleware(Throttle::per_minute(120).bucket("google-calendar-webhook"));

    route
        .get("/convite", crate::http::handlers::invite_registration::create)
        .middleware(laravel::http::middleware::ValidateSignature)
        .middleware(Throttle::per_minute(10).bucket("invite-register"));
    route
        .post("/convite", crate::http::handlers::invite_registration::store)
        .middleware(laravel::http::middleware::ValidateSignature)
        .middleware(Throttle::per_minute(10).bucket("invite-register-submit"));

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", session::destroy);
        route.get("/bug-reports", crate::http::handlers::bug_reports::index);
        route.post("/bug-reports", crate::http::handlers::bug_reports::store);
        route.delete("/bug-reports/{bug_report}", crate::http::handlers::bug_reports::destroy);
        route.post(
            "/app-tour/completion",
            crate::http::handlers::app_tour_completion::store,
        );

        route.get("/email/verify", email_verification::show);
        route
            .get("/email/verify/{id}/{hash}", email_verification::update)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));
        route
            .post(
                "/email/verification-notification",
                email_verification_notification::store,
            )
            .middleware(Throttle::per_minute(6).bucket("verification-resend"));

        route.get("/inicio", dashboard::show);
        route.permanent_redirect("/dashboard", "/inicio");
        route.get("/statistics", crate::http::handlers::statistics::index);
        route.get(
            "/procedures/{procedure}/agreement",
            crate::http::handlers::procedure_agreements::show,
        );
        route.post(
            "/procedures/{procedure}/agreement",
            crate::http::handlers::procedure_agreements::store,
        );
        route.get("/patients", patients::index);
        route.post("/patients", patients::store);
        route.get("/patients/{patient}", patients::show);
        route.put("/patients/{patient}", patients::update);
        route.post("/patients/{patient}/contacts", patients::contacts::store);
        route.put(
            "/patients/{patient}/contacts/{patient_contact}",
            patients::contacts::update,
        );
        route.delete(
            "/patients/{patient}/contacts/{patient_contact}",
            patients::contacts::destroy,
        );
        route.put("/patients/{patient}/follow-up", patients::follow_up::update);
        route.get(
            "/patients/{patient}/prontuario",
            crate::http::handlers::patients::prontuario::create,
        );
        route.get(
            "/patients/{patient}/prontuario/pdf",
            crate::http::handlers::patients::prontuario::show,
        );
        route.post("/patients/{patient}/archive", patients::archive::store);
        route.post("/patients/{patient}/result-page", patients::result_page::store);
        route.put("/patients/{patient}/result-page", patients::result_page::update);
        route.delete("/patients/{patient}/result-page", patients::result_page::destroy);
        route.get(
            "/patients/{patient}/agreements/anamnese",
            crate::http::handlers::patients::agreements::anamnese::show,
        );
        route.post(
            "/patients/{patient}/agreements/anamnese",
            crate::http::handlers::patients::agreements::anamnese::store,
        );
        route.get(
            "/patients/{patient}/agreements/image-authorization",
            crate::http::handlers::patients::agreements::image_authorization::show,
        );
        route.post(
            "/patients/{patient}/agreements/image-authorization",
            crate::http::handlers::patients::agreements::image_authorization::store,
        );
        route.get(
            "/patients/{patient}/agreements/contrato-pagamento-antecipado",
            crate::http::handlers::patients::agreements::prepaid_contract::create,
        );
        route.post(
            "/patients/{patient}/agreements/contrato-pagamento-antecipado",
            crate::http::handlers::patients::agreements::prepaid_contract::store,
        );
        route.put(
            "/patients/{patient}/agreements/contrato-pagamento-antecipado/identity",
            crate::http::handlers::patients::agreements::prepaid_contract::identity::update,
        );
        route.get(
            "/patients/{patient}/agreements/contrato-pagamento-antecipado/{patient_agreement}",
            crate::http::handlers::patients::agreements::prepaid_contract::show,
        );
        route.put(
            "/patients/{patient}/agreements/contrato-pagamento-antecipado/{patient_agreement}",
            crate::http::handlers::patients::agreements::prepaid_contract::update,
        );
        route.delete(
            "/patients/{patient}/agreements/contrato-pagamento-antecipado/{patient_agreement}",
            crate::http::handlers::patients::agreements::prepaid_contract::destroy,
        );
        route.post(
            "/patients/{patient}/agreements/contrato-pagamento-antecipado/{patient_agreement}/signature",
            crate::http::handlers::patients::agreements::prepaid_contract::signature::store,
        );
        route.get(
            "/patients/{patient}/agreements/contrato-servicos",
            crate::http::handlers::patients::agreements::service_contract::show,
        );
        route.post(
            "/patients/{patient}/agreements/contrato-servicos",
            crate::http::handlers::patients::agreements::service_contract::store,
        );
        route.post(
            "/patients/{patient}/agreements/contrato-servicos/draft",
            crate::http::handlers::patients::agreements::service_contract::draft::store,
        );
        route.put(
            "/patients/{patient}/agreements/contrato-servicos/identity",
            crate::http::handlers::patients::agreements::service_contract::identity::update,
        );
        route.get(
            "/patients/{patient}/agreements/desistencia-interrupcao",
            crate::http::handlers::patients::agreements::desistencia::show,
        );
        route.post(
            "/patients/{patient}/agreements/desistencia-interrupcao",
            crate::http::handlers::patients::agreements::desistencia::store,
        );
        route.post(
            "/patients/{patient}/agreements/desistencia-interrupcao/draft",
            crate::http::handlers::patients::agreements::desistencia::draft::store,
        );
        route.get("/patients/{patient}/procedures/create", patients::procedures::create);
        route
            .post("/patients/{patient}/procedures", patients::procedures::store)
            .middleware(LimitUploads::megabytes(200))
            .middleware(Timeout::after(2.minutes()));
        route.get(
            "/patients/{patient}/procedures/{procedure}/edit",
            patients::procedures::edit,
        );
        route
            .put(
                "/patients/{patient}/procedures/{procedure}",
                patients::procedures::update,
            )
            .middleware(LimitUploads::megabytes(200))
            .middleware(Timeout::after(2.minutes()));
        route.delete(
            "/patients/{patient}/procedures/{procedure}",
            patients::procedures::destroy,
        );
        route.delete(
            "/patients/{patient}/procedures/{procedure}/photos/{procedure_photo}",
            patients::photos::destroy,
        );
        // Phone photos run to several megabytes each, and a batch may hold 20.
        route
            .post(
                "/patients/{patient}/procedures/{procedure}/photos",
                patients::photos::store,
            )
            .middleware(LimitUploads::megabytes(200))
            .middleware(Timeout::after(2.minutes()));
        route.get("/cep/{cep}", cep::show);
        route.post(
            "/patients/{patient}/signing-links",
            crate::http::handlers::signing_links::store,
        );
        route.post(
            "/signing-links/{signing_link}/refresh",
            crate::http::handlers::signing_links::refresh::store,
        );
        route.post(
            "/signing-links/{signing_link}/deliveries",
            crate::http::handlers::signing_links::deliveries::store,
        );
        route.post(
            "/documents/signing-links",
            crate::http::handlers::signing_links::documents::store,
        );
        route.get(
            "/scheduling/patients",
            crate::http::handlers::scheduling::patients::index,
        );
        route.get(
            "/appointments/conflict",
            crate::http::handlers::scheduling::conflicts::show,
        );
        route.post(
            "/appointments/{appointment}/whatsapp-opening",
            crate::http::handlers::scheduling::whatsapp_openings::store,
        );
        route.post("/appointments", crate::http::handlers::scheduling::appointments::store);
        route.post(
            "/evaluation-requests/{evaluation_request}/patient",
            crate::http::handlers::evaluation_requests::patient::store,
        );
        route.delete(
            "/evaluation-requests/{evaluation_request}",
            crate::http::handlers::evaluation_requests::destroy,
        );
        route.delete(
            "/accepted-quotes/{treatment_plan_answer}",
            crate::http::handlers::accepted_quotes::destroy,
        );
        route.delete(
            "/return-requests/{return_request}",
            crate::http::handlers::return_requests::destroy,
        );
        route.post(
            "/unlinked-google-slots/{unlinked_google_slot}/links",
            crate::http::handlers::scheduling::unlinked_slot_links::store,
        );
        route.get(
            "/appointments/{appointment}/edit",
            crate::http::handlers::scheduling::appointments::edit,
        );
        route.put(
            "/appointments/{appointment}",
            crate::http::handlers::scheduling::appointments::update,
        );
        route.post(
            "/appointments/{appointment}/confirmation",
            crate::http::handlers::scheduling::confirmation::store,
        );
        route.delete(
            "/appointments/{appointment}/confirmation",
            crate::http::handlers::scheduling::confirmation::destroy,
        );
        route.post(
            "/appointments/{appointment}/outcome",
            crate::http::handlers::scheduling::outcome::store,
        );
        route.delete(
            "/appointments/{appointment}/outcome",
            crate::http::handlers::scheduling::outcome::destroy,
        );
        route.get(
            "/patients/{patient}/appointments/{appointment}/procedure",
            crate::http::handlers::scheduling::procedure_links::create,
        );
        route.post(
            "/patients/{patient}/procedures/{procedure}/returns",
            crate::http::handlers::procedure_returns::store,
        );
        route.put(
            "/patients/{patient}/procedures/{procedure}/returns/{procedure_return}",
            crate::http::handlers::procedure_returns::update,
        );
        route.delete(
            "/patients/{patient}/procedures/{procedure}/returns/{procedure_return}",
            crate::http::handlers::procedure_returns::destroy,
        );
        route.get(
            "/patients/{patient}/agreements",
            crate::http::handlers::patients::agreements::index,
        );
        route.delete(
            "/patients/{patient}/agreements/{patient_agreement}",
            crate::http::handlers::patients::agreements::destroy,
        );

        route.get("/treatment-plans", treatment_plans::index);
        route.get("/gallery", crate::http::handlers::gallery::index);
        route.get("/documents", crate::http::handlers::documents::index);
        route.get("/print/{type}/{model_id}", crate::http::handlers::print::show);
        route.get("/agenda", crate::http::handlers::agenda::index);
        route.post(
            "/appointments/{appointment}/moves",
            crate::http::handlers::scheduling::moves::store,
        );
        route.delete("/treatment-plans/{treatment_plan}", treatment_plans::destroy);
        route.put(
            "/treatment-plans/{treatment_plan}/status",
            treatment_plans::status::update,
        );
        route.post(
            "/treatment-plans/{treatment_plan}/copies",
            treatment_plans::copies::store,
        );
        route.get("/treatment-plans/{treatment_plan}/edit", treatment_plans::edit);
        route.get(
            "/treatment-plans/{treatment_plan}/pdf",
            crate::http::handlers::treatment_plans::pdf::show,
        );
        route.post(
            "/treatment-plans/{treatment_plan}/pdf",
            crate::http::handlers::treatment_plans::pdf::store,
        );
        route.post(
            "/treatment-plans/{treatment_plan}/link",
            crate::http::handlers::treatment_plans::links::store,
        );
        route
            .put("/treatment-plans/{treatment_plan}", treatment_plans::update)
            .middleware(LimitUploads::megabytes(20))
            .middleware(Timeout::after(2.minutes()));
        route.get("/treatment-plans/create", treatment_plans::create);
        route
            .post("/treatment-plans", treatment_plans::store)
            .middleware(LimitUploads::megabytes(20))
            .middleware(Timeout::after(2.minutes()));

        route.get("/settings", settings::profile::show);
        route.get("/settings/profile", async || Redirect::to("/settings"));
        route.redirect("/settings/security", "/settings#seguranca");
        route.patch("/settings/profile", settings::profile::update);
        route.put("/settings/signature", settings::signature::store);
        route.delete("/settings/signature", settings::signature::destroy);
        route.post("/settings/electronic-terms", settings::electronic_terms::store);
        route.post(
            "/settings/password-confirmation",
            settings::password_confirmation::store,
        );
        route.post("/settings/two-factor", settings::two_factor::store);
        route.delete("/settings/two-factor", settings::two_factor::destroy);
        route.post(
            "/settings/two-factor/confirmation",
            settings::two_factor_confirmation::store,
        );
        route.post(
            "/settings/two-factor/recovery-codes",
            settings::two_factor_recovery_codes::store,
        );
        route.put("/settings/password", settings::password::update);
        route.delete("/settings/account", settings::account::destroy);
        route.get("/settings/price-page", settings::price_page::show);
        route.put("/settings/price-page", settings::price_page::update);
        route.get("/settings/catalog", settings::catalog::index);
        route.post("/settings/catalog", settings::catalog::store);
        route.put("/settings/catalog/{service_catalog_item}", settings::catalog::update);
        route.delete("/settings/catalog/{service_catalog_item}", settings::catalog::destroy);
        route.put("/settings/return-intervals", settings::return_intervals::update);
        route
            .get(
                "/settings/security/google/connect",
                crate::http::handlers::settings::google_account::create,
            )
            .middleware(Throttle::per_minute(10).bucket("google-oauth"));
        route.delete(
            "/settings/security/google",
            crate::http::handlers::settings::google_account::destroy,
        );
        route
            .get(
                "/settings/google-calendar/connect",
                crate::http::handlers::settings::google_calendar::create,
            )
            .middleware(Throttle::per_minute(10).bucket("google-oauth"));
        route.delete(
            "/settings/google-calendar",
            crate::http::handlers::settings::google_calendar::destroy,
        );
        route.post(
            "/settings/google-calendar/recreation",
            crate::http::handlers::settings::google_calendar_recreation::store,
        );
    });

    route
        .prefix("/admin")
        .middleware(Authenticate)
        .middleware(crate::http::middleware::ensure_user_is_admin)
        .group(|route| {
            route.get("/users", crate::http::handlers::admin::users::index);
            route.post(
                "/users/{user}/suspension",
                crate::http::handlers::admin::users::suspension::store,
            );
            route.delete(
                "/users/{user}/suspension",
                crate::http::handlers::admin::users::suspension::destroy,
            );
            route.get("/rede", crate::http::handlers::admin::network::index);
            route.get(
                "/reports/{bug_report}/attachment",
                crate::http::handlers::admin::reports::attachment::show,
            );
            route.post(
                "/users/{user}/beta-tester",
                crate::http::handlers::admin::users::beta_tester::store,
            );
            route.delete(
                "/users/{user}/beta-tester",
                crate::http::handlers::admin::users::beta_tester::destroy,
            );
            route.get("/leads", crate::http::handlers::admin::leads::index);
            route.post(
                "/leads/{lead}/invitation",
                crate::http::handlers::admin::leads::invitation::store,
            );
            route.get(
                "/invitations/{invitation}/whatsapp",
                crate::http::handlers::admin::invitations::whatsapp::show,
            );
            route.post("/invitations", crate::http::handlers::admin::invitations::store);
            route.post(
                "/invitations/{invitation}/resend",
                crate::http::handlers::admin::invitations::resend::store,
            );
            route.put(
                "/invitations/{invitation}/phone",
                crate::http::handlers::admin::invitations::phone::update,
            );
        });

    route.fallback(async || laravel::abort(404));
}
