use laravel::foundation::ApplicationBuilder;
use laravel::head::{Head, Icon, ImageType, OgType, Robots, TwitterCard};
use laravel::validation::PasswordRule;
use laravel::{Application, inertia, model};

use crate::config::proxies::TrustedProxies;
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::routes;
use crate::support::smtp::{Smtp, SmtpTransport};

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_services(|app| {
            app.instance(PasswordRule::min(10).letters().mixed_case().numbers());
            app.mail().extend("smtp", async |_app, mailer| {
                SmtpTransport::new(mailer.settings::<Smtp>()?)
            });
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_head(|head, config| {
            head.defaults(
                Head::new()
                    .title_template("%s — VisoCare")
                    .canonical()
                    .og_type(OgType::Website)
                    .og_site_name(&config.app.name)
                    .og_locale("pt_BR")
                    .twitter_card(TwitterCard::SummaryLargeImage)
                    .theme_color("#FAF8F5")
                    .icon(Icon::new("/favicon.ico"))
                    .icon(Icon::new("/favicon.webp").mime(ImageType::Webp))
                    .apple_touch_icon(Icon::new("/apple-touch-icon.webp"))
                    .manifest("/site.webmanifest"),
            );

            head.errors(Head::new().robots([Robots::NoIndex, Robots::Follow]));
        })
        .with_errors(|errors, _| {
            errors.respond(crate::http::handlers::waitlist::expired_form);
        })
        .with_routing(|routing, config| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .routes(routes::seo::routes)
                .health("/up");

            // Nothing authenticates a call to it yet...
            if config.app.env.is_local() {
                routing.routes(routes::mcp::routes);
            }
        })
        .with_middleware(|middleware, config| {
            // Set even when empty: a list the app never gives makes the
            // framework trust every proxy on Laravel Cloud, letting a client
            // forge the IP written onto its own signature.
            let proxies = config.section::<TrustedProxies>().proxies();
            if let Err(error) = middleware.try_trust_proxies(&proxies) {
                tracing::error!("TRUSTED_PROXIES is invalid, trusting no proxies: {error}");
                middleware.trust_proxies(Vec::<String>::new());
            }

            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
