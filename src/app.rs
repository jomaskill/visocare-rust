use laravel::foundation::ApplicationBuilder;
use laravel::head::{Head, Icon, ImageType, OgType, Robots, TwitterCard};
use laravel::validation::PasswordRule;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_services(|app| {
            app.instance(PasswordRule::min(10).letters().mixed_case().numbers());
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
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .routes(routes::seo::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
