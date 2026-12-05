use app::models::{Lead, LeadProfession, LeadStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

#[laravel::test]
async fn a_guest_is_sent_to_login(app: Application) {
    app.get("/admin/leads").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn a_professional_is_forbidden(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/admin/leads").acting_as(&user).await.assert_status(403);

    Ok(())
}

#[laravel::test]
async fn an_admin_sees_leads_newest_first_with_every_column(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Lead::factory() {
        name: "Lead Antigo",
        whatsapp: "5531999998888",
        email: "antigo@example.com",
        profession: LeadProfession::Doctor,
        interested_in_nudges: true,
        created_at: at("2026-09-01T01:30:00Z"),
    })
    .await?;
    create!(Lead::factory() {
        name: "Lead Recente",
        status: LeadStatus::Invited,
        created_at: at("2026-09-02T12:00:00Z"),
    })
    .await?;

    app.get("/admin/leads")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Leads")
        .equals("leads.total", 2)
        .equals("leads.data.0.name", "Lead Recente")
        .equals("leads.data.0.status", "convidado")
        .equals("leads.data.0.statusLabel", "Convidado")
        .equals("leads.data.1.name", "Lead Antigo")
        .equals("leads.data.1.whatsapp", "(31) 99999-8888")
        .equals("leads.data.1.email", "antigo@example.com")
        .equals("leads.data.1.profession", "Médico(a)")
        .equals("leads.data.1.interestedInNudges", true)
        .equals("leads.data.1.createdAt", "31/08/2026 22:30")
        .equals("leads.data.1.status", "novo");

    Ok(())
}

#[laravel::test]
async fn the_list_pages_by_25(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    for minute in 1..=26 {
        create!(Lead::factory() {
            name: format!("Lead {minute:02}"),
            created_at: laravel::now().timestamp() + minute.minutes(),
        })
        .await?;
    }

    app.get("/admin/leads")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("leads.data", 25)
        .equals("leads.data.0.name", "Lead 26");

    app.get("/admin/leads?page=2")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("leads.data", 1)
        .equals("leads.data.0.name", "Lead 01");

    Ok(())
}

#[laravel::test]
async fn the_status_filter_narrows_the_list(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Lead::factory() { name: "Lead Novo" }).await?;
    create!(Lead::factory() { name: "Lead Convidado", status: LeadStatus::Invited }).await?;
    create!(Lead::factory() { name: "Lead Cadastrado", status: LeadStatus::Registered }).await?;

    for (status, expected) in [
        ("novo", "Lead Novo"),
        ("convidado", "Lead Convidado"),
        ("cadastrado", "Lead Cadastrado"),
    ] {
        app.get(format!("/admin/leads?status={status}"))
            .acting_as(&admin)
            .await
            .assert_inertia()
            .equals("status", status)
            .has_count("leads.data", 1)
            .equals("leads.data.0.name", expected);
    }

    app.get("/admin/leads")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("status", serde_json::Value::Null)
        .has_count("leads.data", 3);

    Ok(())
}

#[laravel::test]
async fn a_tampered_status_lists_every_lead(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Lead::factory() { name: "Lead Qualquer" }).await?;
    create!(Lead::factory() { status: LeadStatus::Invited }).await?;

    app.get("/admin/leads?status=hacked")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("status", serde_json::Value::Null)
        .has_count("leads.data", 2);

    Ok(())
}

#[laravel::test]
async fn the_filter_survives_paging(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    Lead::factory().count(26).create().await?;

    app.get("/admin/leads?status=novo")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("leads.next_page_url", |url: String| url.contains("status=novo"));

    Ok(())
}

#[laravel::test]
async fn a_registered_lead_shows_when_the_account_was_created(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    create!(Lead::factory() {
        status: LeadStatus::Registered,
        registered_at: at("2026-09-10T01:30:00Z"),
        invite_expires_at: at("2026-09-12T12:00:00Z"),
    })
    .await?;

    app.get("/admin/leads")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("leads.data.0.registeredAt", "09/09/2026 22:30");

    Ok(())
}

#[laravel::test]
async fn an_invite_reads_as_valid_until_it_expires(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-09-20T12:00:00Z"));

    let admin = User::factory().admin().create().await?;
    create!(Lead::factory() {
        name: "Lead Valido",
        status: LeadStatus::Invited,
        invite_expires_at: at("2026-09-23T12:00:00Z"),
        created_at: at("2026-09-02T12:00:00Z"),
    })
    .await?;
    create!(Lead::factory() {
        name: "Lead Expirado",
        status: LeadStatus::Invited,
        invite_expires_at: at("2026-09-19T12:00:00Z"),
        created_at: at("2026-09-01T12:00:00Z"),
    })
    .await?;

    app.get("/admin/leads")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("leads.data.0.name", "Lead Valido")
        .equals("leads.data.0.inviteIsValid", true)
        .equals("leads.data.0.inviteExpiresAt", "23/09/2026 09:00")
        .equals("leads.data.1.inviteIsValid", false);

    Ok(())
}
