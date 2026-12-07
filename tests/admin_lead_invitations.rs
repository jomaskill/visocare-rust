use app::mail::InviteLink;
use app::models::{Invitation, Lead, LeadStatus, User};
use app::support::invitations::{self, Dispatch};
use laravel::mail;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

fn invite_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_KEY", "base64:2fl+Ktvkfl+Fuz4Qp/A75G2RTiWVA/ZoKZvp6fiiM10="),
            ("APP_URL", "http://localhost"),
        ])
        .create()
}

async fn invite(app: &Application, admin: &User, lead: &Lead, expiry_hours: &str) -> TestResponse {
    app.post(format!("/admin/leads/{}/invitation", lead.id))
        .acting_as(admin)
        .from("/admin/leads")
        .form([("expiry_hours", expiry_hours)])
        .await
}

async fn sole_invitation() -> laravel::Result<Invitation> {
    let mut invitations = Invitation::query().get().await?;
    assert_eq!(invitations.len(), 1);

    Ok(invitations.remove(0))
}

#[laravel::test]
async fn a_guest_is_sent_to_login(app: Application) -> laravel::Result<()> {
    let lead = Lead::factory().create().await?;

    app.post(format!("/admin/leads/{}/invitation", lead.id))
        .form([("expiry_hours", "72")])
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn a_professional_is_refused_and_the_lead_stays_novo(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let lead = Lead::factory().create().await?;

    invite(&app, &user, &lead, "72").await.assert_status(403);

    assert_eq!(Lead::find_or_fail(lead.id).await?.status, LeadStatus::New);
    assert_eq!(Invitation::query().count().await?, 0);
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn inviting_stamps_the_lead_records_the_invite_and_mails_the_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    app.freeze_second();

    let admin = User::factory().admin().create().await?;
    let lead = create!(Lead::factory() { whatsapp: "5531998765432" }).await?;

    invite(&app, &admin, &lead, "72")
        .await
        .assert_redirect_to("/admin/leads");

    let lead = Lead::find_or_fail(lead.id).await?;
    let expires_at = laravel::now().plus(72.hours()).timestamp();
    assert_eq!(lead.status, LeadStatus::Invited);
    assert_eq!(lead.invited_by_user_id, Some(admin.id));
    assert_eq!(lead.invited_at, Some(laravel::now().timestamp()));
    assert_eq!(lead.invite_expires_at, Some(expires_at));

    let invitation = sole_invitation().await?;
    assert_eq!(invitation.lead_id, Some(lead.id));
    assert_eq!(invitation.invited_by_user_id, Some(admin.id));
    assert_eq!(invitation.recipient_name, lead.name);
    assert_eq!(invitation.recipient_email, lead.email);
    assert_eq!(invitation.phone.as_deref(), Some("5531998765432"));
    assert_eq!(invitation.expires_at, expires_at);

    let link = invitation.signed_url()?;
    assert!(link.contains(&format!("invitation={}", invitation.id)));
    assert!(link.contains(&format!("expires={}", expires_at.as_second())));

    mail.assert_sent_times::<InviteLink>(1);
    mail.assert_sent_where::<InviteLink>(|sent| sent.has_to(&lead.email) && sent.mailable().invite_url == link);

    app.get(&link).await.assert_ok();

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn the_link_is_flashed_back_to_the_list(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    app.freeze_second();

    let admin = User::factory().admin().create().await?;
    let lead = Lead::factory().create().await?;

    let page = app
        .post(format!("/admin/leads/{}/invitation", lead.id))
        .acting_as(&admin)
        .from("/admin/leads")
        .form([("expiry_hours", "168")])
        .follow_redirects()
        .await
        .assert_inertia();

    let link = sole_invitation().await?.signed_url()?;

    page.component("admin/Leads")
        .flash("inviteLink", link)
        .equals("leads.data.0.status", "convidado")
        .equals("leads.data.0.inviteIsValid", true);

    Ok(())
}

#[laravel::test]
async fn every_allowed_expiry_is_honoured(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    app.freeze_second();

    let admin = User::factory().admin().create().await?;

    for hours in [24, 72, 168, 720] {
        let lead = Lead::factory().create().await?;

        invite(&app, &admin, &lead, &hours.to_string()).await.assert_redirect();

        assert_eq!(
            Lead::find_or_fail(lead.id).await?.invite_expires_at,
            Some(laravel::now().plus(hours.hours()).timestamp()),
        );
    }

    Ok(())
}

#[laravel::test]
async fn a_tampered_expiry_falls_back_to_72_hours(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    app.freeze_second();

    let admin = User::factory().admin().create().await?;

    for tampered in ["99999", "0", "-1", "abc", ""] {
        let lead = Lead::factory().create().await?;

        invite(&app, &admin, &lead, tampered).await.assert_redirect();

        assert_eq!(
            Lead::find_or_fail(lead.id).await?.invite_expires_at,
            Some(laravel::now().plus(72.hours()).timestamp()),
        );
    }

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn re_inviting_reuses_the_invitation_refreshes_the_expiry_and_mails_again(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();
    app.freeze_second();

    let admin = User::factory().admin().create().await?;
    let lead = Lead::factory().create().await?;

    invite(&app, &admin, &lead, "72").await.assert_redirect();
    let first = sole_invitation().await?;
    let first_link = first.signed_url()?;

    app.travel(1.hours());

    invite(&app, &admin, &lead, "24").await.assert_redirect();
    let second = sole_invitation().await?;
    let second_link = second.signed_url()?;

    assert_eq!(second.id, first.id);
    assert_ne!(second_link, first_link);
    assert_eq!(Lead::query().count().await?, 1);

    let lead = Lead::find_or_fail(lead.id).await?;
    assert_eq!(lead.status, LeadStatus::Invited);
    assert_eq!(
        lead.invite_expires_at,
        Some(laravel::now().plus(24.hours()).timestamp())
    );
    assert_eq!(second.expires_at, laravel::now().plus(24.hours()).timestamp());

    mail.assert_sent_times::<InviteLink>(2);

    app.get(&first_link).await.assert_ok();
    app.get(&second_link).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn an_earlier_invitation_to_the_same_email_is_reused_whatever_its_case(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();

    let admin = User::factory().admin().create().await?;
    let lead = create!(Lead::factory() { email: "ana@example.com" }).await?;
    let earlier = create!(Invitation::factory() { recipient_email: "ANA@example.com" }).await?;

    invite(&app, &admin, &lead, "72").await.assert_redirect();

    let invitation = sole_invitation().await?;
    assert_eq!(invitation.id, earlier.id);
    assert_eq!(invitation.lead_id, Some(lead.id));

    Ok(())
}

#[laravel::test]
async fn a_registered_lead_is_never_re_invited(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let admin = User::factory().admin().create().await?;
    let lead = create!(Lead::factory() { status: LeadStatus::Registered }).await?;

    invite(&app, &admin, &lead, "72")
        .await
        .assert_redirect_to("/admin/leads");

    let lead = Lead::find_or_fail(lead.id).await?;
    assert_eq!(lead.status, LeadStatus::Registered);
    assert_eq!(lead.invited_at, None);
    assert_eq!(Invitation::query().count().await?, 0);
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn an_unknown_lead_is_not_found(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/leads/999999/invitation")
        .acting_as(&admin)
        .form([("expiry_hours", "72")])
        .await
        .assert_status(404);

    Ok(())
}

#[laravel::test]
async fn inviting_writes_nothing_but_the_lead(_app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let admin = User::factory().admin().create().await?;
    let mut lead = Lead::factory().create().await?;

    lead.invite(&admin, 72).await?;

    assert_eq!(Lead::find_or_fail(lead.id).await?.status, LeadStatus::Invited);
    assert_eq!(Invitation::query().count().await?, 0);
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn an_expiry_outside_the_allow_list_leaves_the_lead_untouched(_app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let mut lead = Lead::factory().create().await?;

    for hours in [9999, 0, -1] {
        assert!(lead.invite(&admin, hours).await.is_err());
    }

    let lead = Lead::find_or_fail(lead.id).await?;
    assert_eq!(lead.status, LeadStatus::New);
    assert_eq!(lead.invited_at, None);

    Ok(())
}

#[laravel::test]
async fn inviting_a_registered_lead_never_demotes_it(app: Application) -> laravel::Result<()> {
    app.freeze_second();

    let admin = User::factory().admin().create().await?;
    let mut lead = create!(Lead::factory() {
        status: LeadStatus::Registered,
        registered_at: laravel::now(),
    })
    .await?;

    lead.invite(&admin, 72).await?;

    let lead = Lead::find_or_fail(lead.id).await?;
    assert_eq!(lead.status, LeadStatus::Registered);
    assert_eq!(lead.registered_at, Some(laravel::now().timestamp()));
    assert_eq!(
        lead.invite_expires_at,
        Some(laravel::now().plus(72.hours()).timestamp())
    );

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn a_recipient_without_a_lead_is_still_invited(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let admin = User::factory().admin().create().await?;

    let link = invitations::send(Dispatch {
        admin: &admin,
        recipient_name: "Dra. Ana".to_owned(),
        recipient_email: "ana@example.com".to_owned(),
        expiry_hours: 72,
        lead: None,
        invitation: None,
        phone: None,
    })
    .await?;

    let invitation = sole_invitation().await?;
    assert_eq!(invitation.lead_id, None);
    assert!(link.contains(&format!("invitation={}", invitation.id)));

    mail.assert_sent_where::<InviteLink>(|sent| sent.has_to("ana@example.com"));
    app.get(&link).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn sending_refuses_bad_input_and_sends_nothing(_app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let admin = User::factory().admin().create().await?;
    let dispatch = |name: &str, email: &str, hours: i64, phone: Option<&str>| Dispatch {
        admin: &admin,
        recipient_name: name.to_owned(),
        recipient_email: email.to_owned(),
        expiry_hours: hours,
        lead: None,
        invitation: None,
        phone: phone.map(str::to_owned),
    };

    for bad in [
        dispatch("Ana", "ana@example.com", 9999, None),
        dispatch(&"a".repeat(121), "ana@example.com", 72, None),
        dispatch("Ana", &format!("{}@example.com", "a".repeat(190)), 72, None),
        dispatch("Ana", "ana@example.com", 72, Some("123")),
    ] {
        assert!(invitations::send(bad).await.is_err());
    }

    assert_eq!(Invitation::query().count().await?, 0);
    mail.assert_nothing_sent();

    Ok(())
}
