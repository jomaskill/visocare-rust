use app::mail::InviteLink;
use app::models::{Invitation, Lead, LeadStatus, User};
use laravel::mail;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Dates;

const INVALID_PHONE: &str = "Informe um WhatsApp válido, no formato (31) 99999-8888.";

fn invite_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_KEY", "base64:2fl+Ktvkfl+Fuz4Qp/A75G2RTiWVA/ZoKZvp6fiiM10="),
            ("APP_URL", "http://localhost"),
        ])
        .create()
}

async fn invite(app: &Application, admin: &User, fields: &[(&str, &str)]) -> TestResponse {
    app.post("/admin/invitations")
        .acting_as(admin)
        .from("/admin/users")
        .form(fields.to_vec())
        .await
}

async fn resend(app: &Application, admin: &User, invitation: &Invitation) -> TestResponse {
    app.post(format!("/admin/invitations/{}/resend", invitation.id))
        .acting_as(admin)
        .from("/admin/users")
        .await
}

async fn edit_phone(app: &Application, admin: &User, invitation: &Invitation, phone: &str) -> TestResponse {
    app.put(format!("/admin/invitations/{}/phone", invitation.id))
        .acting_as(admin)
        .from("/admin/users")
        .form([("phone", phone)])
        .await
}

async fn sole_invitation() -> laravel::Result<Invitation> {
    let mut invitations = Invitation::query().get().await?;
    assert_eq!(invitations.len(), 1);

    Ok(invitations.remove(0))
}

#[laravel::test(app = invite_app)]
async fn an_invite_mails_the_signed_link_to_the_typed_address(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    app.freeze_second();

    let admin = User::factory().admin().create().await?;

    invite(
        &app,
        &admin,
        &[
            ("name", "Maria Souza"),
            ("email", "convidado@example.com"),
            ("expiry_hours", "168"),
        ],
    )
    .await
    .assert_redirect_to("/admin/users");

    let invitation = sole_invitation().await?;
    assert_eq!(invitation.invited_by_user_id, Some(admin.id));
    assert_eq!(invitation.lead_id, None);
    assert_eq!(invitation.recipient_name, "Maria Souza");
    assert_eq!(invitation.recipient_email, "convidado@example.com");
    assert_eq!(invitation.phone, None);
    assert_eq!(invitation.sent_at, laravel::now().timestamp());
    assert_eq!(invitation.expires_at, laravel::now().plus(168.hours()).timestamp());

    let link = invitation.signed_url()?;
    mail.assert_sent_times::<InviteLink>(1);
    mail.assert_sent_where::<InviteLink>(|sent| {
        sent.has_to("convidado@example.com")
            && sent.mailable().recipient_name == "Maria Souza"
            && sent.mailable().invite_url == link
    });

    app.get(&link).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn the_invite_toast_is_flashed_back_to_the_list(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();

    let admin = User::factory().admin().create().await?;

    app.post("/admin/invitations")
        .acting_as(&admin)
        .from("/admin/users?invitationsPage=2")
        .form([("email", "convidado@example.com")])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("admin/Users")
        .flash("toast", "Convite enviado por e-mail.")
        .equals("invitations.data.0.recipientEmail", "convidado@example.com")
        .equals("invitations.data.0.canResend", true);

    Ok(())
}

#[laravel::test]
async fn without_a_name_the_address_stands_in(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let admin = User::factory().admin().create().await?;

    invite(&app, &admin, &[("name", ""), ("email", "convidado@example.com")])
        .await
        .assert_redirect();

    assert_eq!(sole_invitation().await?.recipient_name, "convidado@example.com");
    mail.assert_sent_where::<InviteLink>(|sent| sent.mailable().recipient_name == "convidado@example.com");

    Ok(())
}

#[laravel::test]
async fn every_allowed_expiry_is_honoured_and_others_fall_back_to_72_hours(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    app.freeze_second();

    let admin = User::factory().admin().create().await?;

    for (index, (selected, hours)) in [
        ("24", 24),
        ("72", 72),
        ("168", 168),
        ("720", 720),
        ("999", 72),
        ("", 72),
    ]
    .into_iter()
    .enumerate()
    {
        let email = format!("convidado{index}@example.com");

        invite(&app, &admin, &[("email", &email), ("expiry_hours", selected)])
            .await
            .assert_redirect();

        let invitation = Invitation::query()
            .filter(Invitation::recipient_email.eq(email.as_str()))
            .first_or_fail()
            .await?;
        assert_eq!(invitation.expires_at, laravel::now().plus(hours.hours()).timestamp());
    }

    Ok(())
}

#[laravel::test]
async fn a_typed_phone_is_stored_normalised(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();

    let admin = User::factory().admin().create().await?;

    invite(
        &app,
        &admin,
        &[("email", "maria@example.com"), ("phone", "(31) 99876-5432")],
    )
    .await
    .assert_redirect();

    assert_eq!(sole_invitation().await?.phone.as_deref(), Some("5531998765432"));

    Ok(())
}

#[laravel::test]
async fn bad_input_is_refused_and_nothing_is_sent(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let admin = User::factory().admin().create().await?;
    let long_name = "Á".repeat(121);
    let long_email = format!("{}@{}.com", "a".repeat(60), "b".repeat(60));

    invite(&app, &admin, &[("email", "")])
        .await
        .assert_invalid_messages(&[("email", "Informe o e-mail do convidado.")]);
    invite(&app, &admin, &[("email", "nao-e-email")])
        .await
        .assert_invalid_messages(&[("email", "Informe um e-mail válido.")]);
    invite(&app, &admin, &[("name", &long_name), ("email", "maria@example.com")])
        .await
        .assert_invalid_messages(&[("name", "O nome deve ter no máximo 120 caracteres.")]);
    invite(&app, &admin, &[("email", &long_email)])
        .await
        .assert_invalid_messages(&[("name", "Informe um nome para e-mails com mais de 120 caracteres.")]);
    invite(&app, &admin, &[("email", "maria@example.com"), ("phone", "12345")])
        .await
        .assert_invalid_messages(&[("phone", INVALID_PHONE)]);

    assert_eq!(Invitation::query().count().await?, 0);
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn an_address_already_invited_in_another_case_refreshes_that_row(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    app.freeze_second();

    let admin = User::factory().admin().create().await?;
    let lead = create!(Lead::factory() { name: "Maria", email: "maria@example.com" }).await?;
    let original = create!(Invitation::factory() {
        lead_id: Some(lead.id),
        recipient_name: "Maria",
        recipient_email: "maria@example.com",
        sent_at: laravel::now().minus(120.hours()).timestamp(),
        expires_at: laravel::now().minus(96.hours()).timestamp(),
    })
    .await?;

    invite(
        &app,
        &admin,
        &[
            ("name", "Maria Souza"),
            ("email", "Maria@Example.COM"),
            ("expiry_hours", "72"),
        ],
    )
    .await
    .assert_redirect();

    let invitation = sole_invitation().await?;
    assert_eq!(invitation.id, original.id);
    assert_eq!(invitation.recipient_name, "Maria Souza");
    assert_eq!(invitation.recipient_email, "maria@example.com");
    assert_eq!(invitation.lead_id, Some(lead.id));
    assert_eq!(invitation.invited_by_user_id, Some(admin.id));
    assert_eq!(invitation.sent_at, laravel::now().timestamp());
    assert_eq!(invitation.expires_at, laravel::now().plus(72.hours()).timestamp());
    mail.assert_sent_times::<InviteLink>(1);

    Ok(())
}

#[laravel::test]
async fn a_resend_refreshes_the_same_row_for_its_original_validity(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    app.freeze_second();

    let admin = User::factory().admin().create().await?;
    let original_sender = User::factory().admin().create().await?;
    let lead = create!(Lead::factory() { name: "Maria Souza", email: "maria@example.com" }).await?;
    let original = create!(Invitation::factory() {
        invited_by_user_id: Some(original_sender.id),
        lead_id: Some(lead.id),
        recipient_name: "Maria Souza",
        recipient_email: "maria@example.com",
        phone: Some("5531998765432"),
        sent_at: laravel::now().minus(240.hours()).timestamp(),
        expires_at: laravel::now().minus(72.hours()).timestamp(),
    })
    .await?;

    resend(&app, &admin, &original).await.assert_redirect_to("/admin/users");

    let resent = sole_invitation().await?;
    let expires_at = laravel::now().plus(168.hours()).timestamp();
    assert_eq!(resent.id, original.id);
    assert_eq!(resent.recipient_name, "Maria Souza");
    assert_eq!(resent.lead_id, Some(lead.id));
    assert_eq!(resent.phone.as_deref(), Some("5531998765432"));
    assert_eq!(resent.invited_by_user_id, Some(admin.id));
    assert_eq!(resent.sent_at, laravel::now().timestamp());
    assert_eq!(resent.expires_at, expires_at);

    let lead = Lead::find_or_fail(lead.id).await?;
    assert_eq!(lead.status, LeadStatus::Invited);
    assert_eq!(lead.invite_expires_at, Some(expires_at));

    mail.assert_sent_times::<InviteLink>(1);
    mail.assert_sent_where::<InviteLink>(|sent| sent.has_to("maria@example.com"));

    Ok(())
}

#[laravel::test]
async fn a_resend_flashes_its_toast(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();

    let admin = User::factory().admin().create().await?;
    let invitation = Invitation::factory().create().await?;

    app.post(format!("/admin/invitations/{}/resend", invitation.id))
        .acting_as(&admin)
        .from("/admin/users")
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Convite reenviado.");

    Ok(())
}

#[laravel::test]
async fn a_resend_with_an_odd_validity_falls_back_to_72_hours(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    app.freeze_second();

    let admin = User::factory().admin().create().await?;
    let invitation = create!(Invitation::factory() {
        sent_at: laravel::now().minus(10.hours()).timestamp(),
        expires_at: laravel::now().minus(5.hours()).timestamp(),
    })
    .await?;

    resend(&app, &admin, &invitation).await.assert_redirect();

    assert_eq!(
        sole_invitation().await?.expires_at,
        laravel::now().plus(72.hours()).timestamp()
    );

    Ok(())
}

#[laravel::test]
async fn a_registered_lead_is_never_resent_and_has_no_resend_button(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let admin = User::factory().admin().create().await?;
    let lead = create!(Lead::factory() { status: LeadStatus::Registered }).await?;
    let invitation = create!(Invitation::factory() {
        lead_id: Some(lead.id),
        recipient_name: lead.name.as_str(),
        recipient_email: lead.email.as_str(),
    })
    .await?;

    resend(&app, &admin, &invitation)
        .await
        .assert_redirect_to("/admin/users");

    let after = Lead::find_or_fail(lead.id).await?;
    assert_eq!(after.status, LeadStatus::Registered);
    assert_eq!(after.invited_at, lead.invited_at);
    assert_eq!(
        Invitation::find_or_fail(invitation.id).await?.sent_at,
        invitation.sent_at
    );
    mail.assert_nothing_sent();

    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("invitations.data.0.canResend", false);

    Ok(())
}

#[laravel::test]
async fn editing_the_phone_stores_it_normalised(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let invitation = create!(Invitation::factory() { phone: None::<String> }).await?;

    edit_phone(&app, &admin, &invitation, "(31) 99999-8888")
        .await
        .assert_redirect_to("/admin/users");

    assert_eq!(
        Invitation::find_or_fail(invitation.id).await?.phone.as_deref(),
        Some("5531999998888")
    );

    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("invitations.data.0.phone", "(31) 99999-8888");

    Ok(())
}

#[laravel::test]
async fn editing_the_phone_flashes_its_toast(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let invitation = Invitation::factory().create().await?;

    app.put(format!("/admin/invitations/{}/phone", invitation.id))
        .acting_as(&admin)
        .from("/admin/users")
        .form([("phone", "(31) 99999-8888")])
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Telefone atualizado.");

    Ok(())
}

#[laravel::test]
async fn clearing_the_phone_removes_it(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let invitation = create!(Invitation::factory() { phone: Some("5531998765432") }).await?;

    edit_phone(&app, &admin, &invitation, "").await.assert_redirect();

    assert_eq!(Invitation::find_or_fail(invitation.id).await?.phone, None);

    Ok(())
}

#[laravel::test]
async fn a_malformed_phone_is_refused_and_left_unchanged(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let invitation = create!(Invitation::factory() { phone: Some("5531998765432") }).await?;

    edit_phone(&app, &admin, &invitation, "999")
        .await
        .assert_invalid_messages(&[("phone", INVALID_PHONE)]);

    assert_eq!(
        Invitation::find_or_fail(invitation.id).await?.phone.as_deref(),
        Some("5531998765432")
    );

    Ok(())
}

#[laravel::test]
async fn the_edited_phone_is_the_one_whatsapp_addresses(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let invitation = create!(Invitation::factory() { phone: None::<String> }).await?;

    edit_phone(&app, &admin, &invitation, "(31) 99999-8888")
        .await
        .assert_redirect();

    let response = app
        .get(format!("/admin/invitations/{}/whatsapp", invitation.id))
        .acting_as(&admin)
        .await;

    assert!(
        response
            .header("location")
            .unwrap_or_default()
            .starts_with("https://wa.me/5531999998888?text=")
    );

    Ok(())
}

#[laravel::test]
async fn a_professional_is_refused_everywhere(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let professional = User::factory().create().await?;
    let invitation = create!(Invitation::factory() { phone: Some("5531998765432") }).await?;

    invite(&app, &professional, &[("email", "convidado@example.com")])
        .await
        .assert_status(403);
    resend(&app, &professional, &invitation).await.assert_status(403);
    edit_phone(&app, &professional, &invitation, "(31) 99999-8888")
        .await
        .assert_status(403);

    let after = sole_invitation().await?;
    assert_eq!(after.sent_at, invitation.sent_at);
    assert_eq!(after.phone.as_deref(), Some("5531998765432"));
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_guest_is_sent_to_login(app: Application) -> laravel::Result<()> {
    let invitation = Invitation::factory().create().await?;

    app.post("/admin/invitations")
        .form([("email", "convidado@example.com")])
        .await
        .assert_redirect_to("/login");
    app.post(format!("/admin/invitations/{}/resend", invitation.id))
        .await
        .assert_redirect_to("/login");

    Ok(())
}
