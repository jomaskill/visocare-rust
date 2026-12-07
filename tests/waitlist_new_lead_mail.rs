use app::http::handlers::waitlist;
use app::mail::NewLeadJoinedWaitlist;
use app::models::{Lead, User};
use laravel::mail;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

fn failing_mailer() -> Application {
    app::testing::configure()
        .with_env("MAIL_MAILER", "resend")
        .with_env("RESEND_API_KEY", "")
        .create()
}

/// Posts a valid signup from its own address, so the route's per-visitor
/// throttle never gets in the way of the global cap under test.
async fn sign_up(app: &Application, number: u8, extra: &[(&str, &str)]) -> TestResponse {
    let token = waitlist::form_token().unwrap();
    let whatsapp = format!("(31) 99999-{:04}", u16::from(number));
    let email = format!("lead{number}@exemplo.com.br");

    app.travel(5.seconds());

    let mut fields = vec![
        ("name", "Ana Souza"),
        ("whatsapp", whatsapp.as_str()),
        ("email", email.as_str()),
        ("profession", "dentista"),
        ("consent", "1"),
        ("t", token.as_str()),
    ];
    fields.extend_from_slice(extra);

    app.post("/lista-de-espera")
        .with_ip([203, 0, 113, number])
        .form(fields)
        .await
}

fn leads_url() -> String {
    format!("{}/admin/leads", laravel::config().app.url.trim_end_matches('/'))
}

#[laravel::test]
async fn a_new_lead_emails_every_admin_and_nobody_else(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let second_admin = User::factory().admin().create().await?;
    let professional = User::factory().create().await?;

    let mail = mail::fake();

    sign_up(&app, 1, &[]).await.assert_redirect_to("/#lista-de-espera");

    app.assert_database_count("leads", 1).await;

    mail.assert_sent_times::<NewLeadJoinedWaitlist>(2);

    for recipient in [&admin, &second_admin] {
        mail.assert_sent_where::<NewLeadJoinedWaitlist>(|sent| {
            sent.has_to(&recipient.email)
                && sent.subject() == "Novo lead na lista de espera da VisoCare"
                && sent.mailable().lead_name == "Ana Souza"
                && sent.mailable().profession_label == "Dentista"
                && sent.mailable().leads_url == leads_url()
        });
    }

    assert!(
        mail.sent::<NewLeadJoinedWaitlist>()
            .iter()
            .all(|sent| !sent.has_to(&professional.email))
    );

    Ok(())
}

#[laravel::test]
async fn the_mail_shows_the_time_in_brasilia_and_links_to_the_leads_page(app: Application) -> laravel::Result<()> {
    User::factory().admin().create().await?;

    let mail = mail::fake();

    sign_up(&app, 1, &[]).await.assert_redirect_to("/#lista-de-espera");

    let lead = Lead::query().first_or_fail().await?;
    let local = lead.created_at.unwrap().in_tz("America/Sao_Paulo")?;
    let date = local.format("%d/%m/%Y").to_string();
    let time = local.format("%H:%M").to_string();

    mail.assert_sent_where::<NewLeadJoinedWaitlist>(|sent| {
        sent.html().is_some_and(|html| {
            html.contains(&format!(
                "Ana Souza (Dentista) entrou na lista de espera em {date} às {time}."
            )) && html.contains(&format!("href=\"{}\"", leads_url()))
                && !html.contains("lead1@exemplo.com.br")
                && !html.contains("5531999990001")
        })
    });

    Ok(())
}

#[laravel::test]
async fn a_lead_name_with_markup_is_escaped(app: Application) -> laravel::Result<()> {
    User::factory().admin().create().await?;

    let mail = mail::fake();

    let token = waitlist::form_token().unwrap();

    app.travel(5.seconds());

    app.post("/lista-de-espera")
        .form([
            ("name", "Ana <b>Souza</b>"),
            ("whatsapp", "(31) 99999-8888"),
            ("email", "ana@exemplo.com.br"),
            ("profession", "dentista"),
            ("consent", "1"),
            ("t", &token),
        ])
        .await
        .assert_redirect_to("/#lista-de-espera");

    mail.assert_sent_where::<NewLeadJoinedWaitlist>(|sent| {
        sent.html()
            .is_some_and(|html| html.contains("Ana &lt;b&gt;Souza&lt;/b&gt;") && !html.contains("<b>Souza</b>"))
    });

    Ok(())
}

#[laravel::test]
async fn a_honeypot_hit_sends_nothing(app: Application) -> laravel::Result<()> {
    User::factory().admin().create().await?;

    let mail = mail::fake();

    sign_up(&app, 1, &[("website", "https://spam.example")])
        .await
        .assert_redirect_to("/#lista-de-espera");

    app.assert_database_empty("leads").await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_submission_made_too_fast_sends_nothing(app: Application) -> laravel::Result<()> {
    User::factory().admin().create().await?;

    let mail = mail::fake();
    let token = waitlist::form_token().unwrap();

    app.post("/lista-de-espera")
        .form([
            ("name", "Ana Souza"),
            ("whatsapp", "(31) 99999-8888"),
            ("email", "ana@exemplo.com.br"),
            ("profession", "dentista"),
            ("consent", "1"),
            ("t", &token),
        ])
        .await
        .assert_redirect_to("/#lista-de-espera");

    app.assert_database_empty("leads").await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_contact_already_on_the_list_sends_nothing(app: Application) -> laravel::Result<()> {
    User::factory().admin().create().await?;
    create!(Lead::factory() { email: "lead1@exemplo.com.br" }).await?;

    let mail = mail::fake();

    sign_up(&app, 1, &[]).await.assert_redirect_to("/#lista-de-espera");

    app.assert_database_count("leads", 1).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn without_admins_the_lead_is_stored_and_nothing_is_sent(app: Application) -> laravel::Result<()> {
    User::factory().create().await?;

    let mail = mail::fake();

    sign_up(&app, 1, &[])
        .await
        .assert_redirect_to("/#lista-de-espera")
        .assert_nothing_reported();

    app.assert_database_count("leads", 1).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn the_admin_mail_stops_after_twenty_signups_an_hour(app: Application) -> laravel::Result<()> {
    User::factory().admin().create().await?;

    let mail = mail::fake();

    for number in 1..=21 {
        sign_up(&app, number, &[]).await.assert_redirect_to("/#lista-de-espera");
    }

    app.assert_database_count("leads", 21).await;
    mail.assert_sent_times::<NewLeadJoinedWaitlist>(20);

    Ok(())
}

#[laravel::test(app = failing_mailer)]
async fn a_failed_send_still_stores_the_lead(app: Application) -> laravel::Result<()> {
    User::factory().admin().create().await?;

    sign_up(&app, 1, &[]).await.assert_redirect_to("/#lista-de-espera");

    app.assert_database_count("leads", 1).await;

    Ok(())
}
