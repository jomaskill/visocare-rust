use app::models::{Invitation, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Dates;
use percent_encoding::percent_decode_str;

fn invite_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_KEY", "base64:2fl+Ktvkfl+Fuz4Qp/A75G2RTiWVA/ZoKZvp6fiiM10="),
            ("APP_URL", "http://localhost"),
        ])
        .create()
}

fn hand_off_path(invitation: &Invitation) -> String {
    format!("/admin/invitations/{}/whatsapp", invitation.id)
}

/// The note typed into the `wa.me` link, decoded.
fn typed_text(location: &str) -> String {
    let (_, text) = location.split_once("?text=").expect("a wa.me link with text");

    percent_decode_str(text).decode_utf8().unwrap().into_owned()
}

#[laravel::test(app = invite_app)]
async fn the_hand_off_addresses_the_invitee_and_embeds_the_signed_link(app: Application) -> laravel::Result<()> {
    app.freeze_second();

    let admin = User::factory().admin().create().await?;
    let invitation = create!(Invitation::factory() {
        recipient_name: "Maria Souza",
        recipient_email: "maria@example.com",
        phone: Some("5531998765432"),
        expires_at: laravel::now().plus(72.hours()).timestamp(),
    })
    .await?;

    let response = app.get(hand_off_path(&invitation)).acting_as(&admin).await;
    response.assert_redirect();

    let location = response.header("location").unwrap_or_default();
    assert!(location.starts_with("https://wa.me/5531998765432?text="));

    let link = invitation.signed_url()?;
    let text = typed_text(location);
    assert!(text.contains("Olá, Maria Souza, tudo bem?"));
    assert!(text.contains(&link));
    assert!(link.contains(&format!("invitation={}", invitation.id)));

    app.get(&link).await.assert_ok();

    Ok(())
}

#[laravel::test(app = invite_app)]
async fn a_direct_invitation_lets_the_admin_pick_the_chat(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let invitation = create!(Invitation::factory() {
        lead_id: None,
        recipient_name: "Maria",
        recipient_email: "maria@example.com",
        expires_at: laravel::now().plus(24.hours()).timestamp(),
    })
    .await?;

    let response = app.get(hand_off_path(&invitation)).acting_as(&admin).await;

    assert!(
        response
            .header("location")
            .unwrap_or_default()
            .starts_with("https://wa.me/?text=")
    );

    Ok(())
}

#[laravel::test]
async fn an_expired_invitation_has_no_hand_off(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let invitation = create!(Invitation::factory() {
        expires_at: laravel::now().minus(1.hours()).timestamp(),
    })
    .await?;

    app.get(hand_off_path(&invitation))
        .acting_as(&admin)
        .await
        .assert_status(404);

    Ok(())
}

#[laravel::test]
async fn a_professional_cannot_open_the_hand_off(app: Application) -> laravel::Result<()> {
    let professional = User::factory().create().await?;
    let invitation = Invitation::factory().create().await?;

    app.get(hand_off_path(&invitation))
        .acting_as(&professional)
        .await
        .assert_status(403);

    Ok(())
}

#[laravel::test]
async fn a_guest_is_sent_to_login(app: Application) -> laravel::Result<()> {
    let invitation = Invitation::factory().create().await?;

    app.get(hand_off_path(&invitation)).await.assert_redirect_to("/login");

    Ok(())
}
