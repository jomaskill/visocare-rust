use app::models::{Invitation, Lead, LeadStatus, ServiceCatalogItem, SubscriptionPlan, User};
use app::support::signatures::professional_terms;
use laravel::db::{self, col};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

/// The key Laravel's own URL signing tests use, so the vectors below can be
/// recomputed with `hash_hmac('sha256', $url, $key)` in PHP.
const KEY: &str = "base64:2fl+Ktvkfl+Fuz4Qp/A75G2RTiWVA/ZoKZvp6fiiM10=";

/// `URL::temporarySignedRoute('invite.register', 2000000000, ['invitation' => 7])`
/// as the PHP app mints it, parameters sorted by name.
const PHP_LINK: &str = "http://localhost/convite?expires=2000000000&invitation=7\
                        &signature=98c1bfb40dbf05d222624ce40c1e28bec830a1d90029bc7bdd292a372c21f707";

/// The same link minted with an expiry already in the past.
const EXPIRED_PHP_LINK: &str = "http://localhost/convite?expires=1700000000&invitation=7\
                                &signature=a25c438da8846097c4b32306600e4c34b2b2a5b3f2f5685890431487fa7b1ac6";

fn invite_app() -> Application {
    app::testing::configure()
        .with_envs([("APP_KEY", KEY), ("APP_URL", "http://localhost")])
        .create()
}

/// A link as the PHP app minted it before invitations were recorded: an
/// expiry and nothing else.
const LEGACY_LINK: &str = "http://localhost/convite?expires=2000000000\
                           &signature=912410566b480e4e782ceffd49eb4403fc05522c2acec1f8aa3018ffa47f3b9c";

/// `URL::signedRoute('invite.register', ['invitation' => 7])`, which never
/// expires and so must never register anyone.
const LINK_WITHOUT_EXPIRY: &str = "http://localhost/convite?invitation=7\
                                   &signature=535eb10462951145132c55303ce42d121ecadff503b41df6e2f0fdc98d0190d7";

/// What `hash_hmac('sha256', 'http://localhost/convite?invitation=7&expires=2000000000', $key)`
/// gives, the check the PHP app runs on a link this application mints.
const MINTED_LINK: &str = "http://localhost/convite?invitation=7&expires=2000000000\
                           &signature=37b24b8d1647e2f4c020afc941991bc2c51cccb258cc9d8e66c42a7dfb5225af";

fn registration(email: &str) -> Vec<(&'static str, String)> {
    vec![
        ("name", "Dra. Ana Costa".into()),
        ("title", "Dra.".into()),
        ("email", email.into()),
        ("council", "cro".into()),
        ("council_registration", "MG-069427".into()),
        ("cpf", "529.982.247-25".into()),
        ("accepted_electronic_terms", "1".into()),
        ("password", "SenhaSegura2026".into()),
        ("password_confirmation", "SenhaSegura2026".into()),
    ]
}

async fn invitation_for(lead: Option<&Lead>, email: &str) -> laravel::Result<Invitation> {
    create!(Invitation::factory() {
        lead_id: lead.map(|lead| lead.id),
        recipient_email: email,
    })
    .await
}

async fn lead_user_id(lead: &Lead) -> laravel::Result<Option<i64>> {
    let user_id: Option<Option<i64>> = db::table("leads")
        .filter(col("id").eq(lead.id))
        .value("user_id")
        .await?;

    Ok(user_id.flatten())
}

async fn registered(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

#[laravel::test(app = invite_app)]
async fn a_link_the_php_app_signed_opens_the_form(app: Application) {
    app.get(PHP_LINK)
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/InviteRegister")
        .equals("action", PHP_LINK.trim_start_matches("http://localhost"))
        .equals("electronicTermsText", professional_terms::CURRENT_TEXT);
}

#[laravel::test(app = invite_app)]
async fn unsigned_tampered_and_expired_links_are_refused(app: Application) {
    app.get("/convite").await.assert_status(403);
    app.get("/convite?expires=2000000000&invitation=7")
        .await
        .assert_status(403);
    app.get(PHP_LINK.replace("invitation=7", "invitation=8"))
        .await
        .assert_status(403);
    app.get(EXPIRED_PHP_LINK).await.assert_status(403);
}

#[laravel::test(app = invite_app)]
async fn minted_links_carry_the_signature_laravel_checks(app: Application) -> laravel::Result<()> {
    let invitation = create!(Invitation::factory() {
        id: 7,
        expires_at: Timestamp::from_second(2_000_000_000)?,
    })
    .await?;

    let url = invitation.signed_url()?;

    assert_eq!(url, MINTED_LINK);

    app.get(&url).await.assert_ok();

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn registering_through_a_lead_invite_creates_a_beta_account_and_signs_in(
    app: Application,
) -> laravel::Result<()> {
    let lead = create!(Lead::factory() { email: "ana@clinica.test" }).await?;
    let url = invitation_for(Some(&lead), "ana@clinica.test").await?.signed_url()?;

    let response = app
        .post(&url)
        .with_ip([203, 0, 113, 7])
        .header("user-agent", "Navegador de Teste")
        .form(registration("ana@clinica.test"))
        .await;

    let user = registered("ana@clinica.test").await?;

    response.assert_redirect_to("/inicio").assert_authenticated_as(&user);

    assert_eq!(user.name, "Dra. Ana Costa");
    assert_eq!(user.slug.as_deref(), Some("dra-ana-costa"));
    assert_eq!(user.title.as_deref(), Some("Dra."));
    assert_eq!(user.cpf.as_deref(), Some("529.982.247-25"));
    assert_eq!(user.professional_registration().as_deref(), Some("CRO MG-069427"));
    assert!(user.email_verified_at.is_some());
    assert!(user.beta_tester_at.is_some());
    assert!(user.has_accepted_electronic_terms(professional_terms::CURRENT_VERSION));
    assert_eq!(user.electronic_terms_ip.as_deref(), Some("203.0.113.7"));
    assert_eq!(user.electronic_terms_user_agent.as_deref(), Some("Navegador de Teste"));
    assert_eq!(user.subscription_plan().await?, SubscriptionPlan::Beta);
    assert!(
        db::table("model_has_roles")
            .join("roles", col("roles.id").eq(col("model_has_roles.role_id")))
            .filter(col("roles.name").eq("beta"))
            .filter(col("model_has_roles.model_type").eq(User::MORPH_TYPE))
            .filter(col("model_has_roles.model_id").eq(user.id))
            .exists()
            .await?
    );
    assert_eq!(user.catalog_items().count().await?, 12);

    let lead = Lead::find_or_fail(lead.id).await?;
    assert_eq!(lead.status, LeadStatus::Registered);
    assert_eq!(lead_user_id(&lead).await?, Some(user.id));

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn a_taken_slug_gets_a_random_suffix(app: Application) -> laravel::Result<()> {
    create!(User::factory() { slug: "dra-ana-costa" }).await?;

    app.post(LEGACY_LINK)
        .form(registration("ana@clinica.test"))
        .await
        .assert_redirect_to("/inicio");

    let slug = registered("ana@clinica.test").await?.slug.unwrap_or_default();

    assert!(slug.starts_with("dra-ana-costa-") && slug.len() == "dra-ana-costa-".len() + 4);

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn the_signed_invitation_wins_over_the_typed_email(app: Application) -> laravel::Result<()> {
    let lead = create!(Lead::factory() { email: "ana@clinica.test" }).await?;
    let url = invitation_for(Some(&lead), "ana@clinica.test").await?.signed_url()?;

    app.post(&url)
        .form(registration("outra@clinica.test"))
        .await
        .assert_redirect();

    let user = registered("outra@clinica.test").await?;

    assert_eq!(lead_user_id(&lead).await?, Some(user.id));

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn a_legacy_link_falls_back_to_the_latest_invitation_for_the_email(app: Application) -> laravel::Result<()> {
    let lead = create!(Lead::factory() { email: "ana@clinica.test", status: LeadStatus::Invited }).await?;
    invitation_for(Some(&lead), "Ana@Clinica.test").await?;

    app.post(LEGACY_LINK)
        .form(registration("ana@clinica.test"))
        .await
        .assert_redirect();

    let user = registered("ana@clinica.test").await?;

    assert_eq!(lead_user_id(&lead).await?, Some(user.id));
    assert_eq!(Lead::find_or_fail(lead.id).await?.status, LeadStatus::Registered);

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn a_direct_invite_falls_back_to_the_one_invited_lead_with_the_email(app: Application) -> laravel::Result<()> {
    let lead = create!(Lead::factory() { email: "ana@clinica.test", status: LeadStatus::Invited }).await?;
    let url = invitation_for(None, "convite-direto@clinica.test")
        .await?
        .signed_url()?;

    app.post(&url)
        .form(registration("ANA@clinica.test"))
        .await
        .assert_redirect();

    let user = registered("ANA@clinica.test").await?;

    assert_eq!(lead_user_id(&lead).await?, Some(user.id));

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn a_new_lead_is_never_linked_by_email(app: Application) -> laravel::Result<()> {
    let lead = create!(Lead::factory() { email: "ana@clinica.test" }).await?;

    app.post(LEGACY_LINK)
        .form(registration("ana@clinica.test"))
        .await
        .assert_redirect_to("/inicio");

    assert_eq!(lead_user_id(&lead).await?, None);
    assert_eq!(Lead::find_or_fail(lead.id).await?.status, LeadStatus::New);

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn an_ambiguous_email_links_neither_lead(app: Application) -> laravel::Result<()> {
    let ana = create!(Lead::factory() { email: "ana@clinica.test", status: LeadStatus::Invited }).await?;
    let capitalised = create!(Lead::factory() { email: "Ana@clinica.test", status: LeadStatus::Invited }).await?;

    app.post(LEGACY_LINK)
        .form(registration("ana@clinica.test"))
        .await
        .assert_redirect_to("/inicio");

    assert_eq!(lead_user_id(&ana).await?, None);
    assert_eq!(lead_user_id(&capitalised).await?, None);

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn an_already_linked_lead_keeps_its_professional(app: Application) -> laravel::Result<()> {
    let existing = User::factory().create().await?;
    let lead = create!(Lead::factory() { email: "ana@clinica.test", status: LeadStatus::Registered }).await?;
    db::table("leads")
        .filter(col("id").eq(lead.id))
        .update(db::values! { user_id: existing.id })
        .await?;
    let url = invitation_for(Some(&lead), "ana@clinica.test").await?.signed_url()?;

    app.post(&url)
        .form(registration("outra-conta@clinica.test"))
        .await
        .assert_redirect_to("/inicio");

    registered("outra-conta@clinica.test").await?;
    assert_eq!(lead_user_id(&lead).await?, Some(existing.id));

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn a_replayed_registration_is_refused_by_the_unique_email(app: Application) -> laravel::Result<()> {
    let lead = create!(Lead::factory() { email: "ana@clinica.test" }).await?;
    let url = invitation_for(Some(&lead), "ana@clinica.test").await?.signed_url()?;

    app.post(&url)
        .form(registration("ana@clinica.test"))
        .await
        .assert_redirect_to("/inicio");
    app.post("/logout").await.assert_redirect();

    app.post(&url)
        .form(registration("ana@clinica.test"))
        .await
        .assert_invalid(&["email"]);

    assert_eq!(
        User::query().filter(User::email.eq("ana@clinica.test")).count().await?,
        1
    );

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn an_expired_link_cannot_register(app: Application) -> laravel::Result<()> {
    app.post(EXPIRED_PHP_LINK)
        .form(registration("ana@clinica.test"))
        .await
        .assert_status(403);

    assert!(
        !User::query()
            .filter(User::email.eq("ana@clinica.test"))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn a_link_that_lapses_while_the_form_is_open_cannot_register(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let invitation = create!(Invitation::factory() { expires_at: laravel::now().plus(1.minute()).timestamp() }).await?;
    let url = invitation.signed_url()?;

    app.get(&url).await.assert_ok();

    app.travel(2.minutes());

    app.post(&url)
        .form(registration("ana@clinica.test"))
        .await
        .assert_status(403);

    assert!(
        !User::query()
            .filter(User::email.eq("ana@clinica.test"))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn a_link_signed_without_an_expiry_cannot_register(app: Application) -> laravel::Result<()> {
    let url = LINK_WITHOUT_EXPIRY;

    app.get(url).await.assert_ok();

    app.post(url)
        .form(registration("ana@clinica.test"))
        .await
        .assert_status(403);

    assert!(
        !User::query()
            .filter(User::email.eq("ana@clinica.test"))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn every_field_is_checked(app: Application) -> laravel::Result<()> {
    app.post(LEGACY_LINK)
        .form([("accepted_electronic_terms", "0")])
        .await
        .assert_invalid(&[
            "name",
            "title",
            "email",
            "council",
            "council_registration",
            "cpf",
            "accepted_electronic_terms",
            "password",
        ]);

    assert_eq!(User::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn an_invalid_cpf_or_mismatched_password_is_refused(app: Application) -> laravel::Result<()> {
    let mut form = registration("ana@clinica.test");
    form[5].1 = "111.111.111-11".into();
    form[8].1 = "OutraSenha2026".into();

    app.post(LEGACY_LINK).form(form).await.assert_invalid_messages(&[
        ("cpf", "O CPF informado não é válido."),
        ("password", "As senhas não coincidem."),
    ]);

    assert!(
        !User::query()
            .filter(User::email.eq("ana@clinica.test"))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn registering_is_throttled_after_ten_attempts(app: Application) -> laravel::Result<()> {
    let url = LEGACY_LINK;

    for _ in 0..10 {
        app.post(url).form([("name", "")]).await.assert_invalid(&["name"]);
    }

    app.post(url)
        .form(registration("ana@clinica.test"))
        .await
        .assert_status(429);

    assert!(
        !User::query()
            .filter(User::email.eq("ana@clinica.test"))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn a_new_professional_starts_with_the_default_catalogue_only_once(app: Application) -> laravel::Result<()> {
    app.post(LEGACY_LINK)
        .form(registration("ana@clinica.test"))
        .await
        .assert_redirect_to("/inicio");

    let user = registered("ana@clinica.test").await?;

    assert_eq!(ServiceCatalogItem::seed_defaults_for(&user).await?, 0);
    assert_eq!(user.catalog_items().count().await?, 12);

    Ok(())
}

const SLACK_WEBHOOK: &str = "https://hooks.slack.com/services/T000/B000/XXXX";

fn invite_app_with_slack() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_KEY", KEY),
            ("APP_URL", "http://localhost"),
            ("LOG_SLACK_REGISTRATIONS_WEBHOOK_URL", SLACK_WEBHOOK),
        ])
        .create()
}

#[laravel::test(app = invite_app_with_slack)]
async fn a_new_registration_is_announced_on_slack(app: Application) -> laravel::Result<()> {
    let http = client::fake().prevent_stray_requests().with("hooks.slack.com/*", 200);
    let url = invitation_for(None, "ana@clinica.test").await?.signed_url()?;

    app.post(&url)
        .form(registration("ana@clinica.test"))
        .await
        .assert_redirect_to("/inicio");

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        let body = String::from_utf8_lossy(request.body());

        request.url() == SLACK_WEBHOOK
            && request.data()["text"] == "Nova conta criada no VisoCare"
            && ["Dra. Ana Costa", "ana@clinica.test", "Dra.", "CRO MG-069427"]
                .iter()
                .all(|value| body.contains(value))
    });

    Ok(())
}

#[laravel::test(app = invite_app_with_slack)]
async fn slack_being_down_never_costs_the_registration(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("hooks.slack.com/*", 500);
    let url = invitation_for(None, "ana@clinica.test").await?.signed_url()?;

    let response = app.post(&url).form(registration("ana@clinica.test")).await;

    let user = registered("ana@clinica.test").await?;

    response.assert_redirect_to("/inicio").assert_authenticated_as(&user);
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn nothing_is_posted_without_a_webhook(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let url = invitation_for(None, "ana@clinica.test").await?.signed_url()?;

    app.post(&url)
        .form(registration("ana@clinica.test"))
        .await
        .assert_redirect_to("/inicio");

    http.assert_nothing_sent();

    Ok(())
}
