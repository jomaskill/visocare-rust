use app::mail::InviteLink;
use app::models::{Invitation, Lead, User};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

const URL: &str = "https://viso.test/convite?expires=123&invitation=1&signature=abcdef";

fn invite(recipient_name: &str, valid_until: Option<&str>) -> InviteLink {
    InviteLink {
        recipient_name: recipient_name.to_owned(),
        invite_url: URL.to_owned(),
        valid_until: valid_until.map(str::to_owned),
    }
}

fn html(mailable: InviteLink) -> laravel::Result<String> {
    Ok(mail::render(mailable)?.html().unwrap_or_default().to_owned())
}

fn positions(html: &str, needles: &[&str]) -> Vec<usize> {
    needles
        .iter()
        .map(|needle| html.find(needle).unwrap_or_else(|| panic!("missing {needle:?}")))
        .collect()
}

fn ascending(positions: &[usize]) -> bool {
    positions.windows(2).all(|pair| pair[0] < pair[1])
}

#[laravel::test]
async fn an_invitation_belongs_to_its_inviter_and_lead(_app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    let lead = Lead::factory().create().await?;
    let invitation = create!(Invitation::factory() { invited_by: &admin, lead: &lead }).await?;

    let loaded = Invitation::query()
        .filter(Invitation::id.eq(invitation.id))
        .with((Invitation::invited_by, Invitation::lead))
        .first_or_fail()
        .await?;

    assert_eq!(loaded.invited_by.as_ref().map(|user| user.id), Some(admin.id));
    assert_eq!(loaded.lead.as_ref().map(|lead| lead.id), Some(lead.id));

    Ok(())
}

#[laravel::test]
async fn deleting_the_lead_or_inviter_keeps_the_invitation(_app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    let lead = Lead::factory().create().await?;
    let invitation = create!(Invitation::factory() { invited_by: &admin, lead: &lead }).await?;

    lead.delete().await?;
    admin.delete().await?;

    let invitation = Invitation::find_or_fail(invitation.id).await?;
    assert_eq!(invitation.lead_id, None);
    assert_eq!(invitation.invited_by_user_id, None);

    Ok(())
}

#[laravel::test]
async fn an_invitation_is_valid_until_it_expires(_app: Application) -> laravel::Result<()> {
    let open = Invitation::factory().create().await?;
    let past: Timestamp = "2026-01-01T00:00:00Z".parse()?;
    let closed = create!(Invitation::factory() { expires_at: past }).await?;

    assert!(!open.is_expired());
    assert_eq!(open.status_label(), "Válido");
    assert!(closed.is_expired());
    assert_eq!(closed.status_label(), "Expirado");

    Ok(())
}

#[laravel::test]
async fn the_invite_is_sent_with_the_beta_subject(_app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let expires_at: Timestamp = "2026-09-27T01:30:00Z".parse()?;
    let invitation = create!(Invitation::factory() {
        recipient_name: "Ana Souza",
        recipient_email: "ana@example.com",
        expires_at: expires_at,
    })
    .await?;

    mail::to(&invitation.recipient_email)
        .send(InviteLink::new(&invitation, URL.to_owned())?)
        .await?;

    mail.assert_sent_where::<InviteLink>(|sent| {
        sent.has_to("ana@example.com")
            && sent.subject() == "Boas-vindas ao beta fechado da VisoCare"
            && sent.mailable().invite_url == URL
            && sent.mailable().valid_until.as_deref() == Some("26/09/2026 às 22:30")
            && sent
                .html()
                .is_some_and(|html| html.contains("Válido até 26/09/2026 às 22:30") && !html.contains("27/09/2026"))
    });

    Ok(())
}

#[laravel::test]
async fn the_link_is_the_button_target_and_the_printed_fallback(_app: Application) -> laravel::Result<()> {
    let html = html(invite("Ana Souza", Some("26/09/2026 às 22:30")))?;
    let escaped = URL.replace('&', "&amp;");

    assert_eq!(html.matches(&format!("href=\"{escaped}\"")).count(), 2);
    assert_eq!(html.matches("Criar minha conta").count(), 2);
    assert!(html.contains(&format!(
        "Link alternativo: <span style=\"color:#C18080;word-break:break-all;\">{escaped}</span>"
    )));

    Ok(())
}

#[laravel::test]
async fn without_an_expiry_the_chip_is_left_out(_app: Application) -> laravel::Result<()> {
    assert!(!html(invite("Ana", None))?.contains("Válido até"));

    Ok(())
}

#[laravel::test]
async fn the_invite_greets_the_recipient_under_a_hidden_preheader(_app: Application) -> laravel::Result<()> {
    let html = html(invite("Ana Souza", Some("26/09/2026 às 22:30")))?;

    assert!(html.contains("<title>Boas-vindas ao beta fechado da VisoCare</title>"));
    assert!(html.contains("@media only screen and (max-width:520px)"));
    assert!(html.contains("Olá, Ana Souza,"));
    assert!(html.contains("Abrimos poucas vagas por vez, e a sua acabou de ser liberada."));
    assert!(!html.contains("lista de espera"));
    assert!(ascending(&positions(
        &html,
        &[
            "display:none",
            "Seu convite pessoal está aqui. Veja o que muda na sua rotina e como começar.",
            "Você está no beta fechado da VisoCare.",
        ],
    )));

    Ok(())
}

#[laravel::test]
async fn the_logo_is_an_absolute_png(_app: Application) -> laravel::Result<()> {
    let html = html(invite("Ana", None))?;

    assert!(html.contains("src=\"http"));
    assert!(html.contains("/images/email/logo.png\""));
    assert!(!html.contains(".webp"));
    assert!(std::path::Path::new("public/images/email/logo.png").exists());

    Ok(())
}

#[laravel::test]
async fn the_sections_and_features_come_in_the_approved_order(_app: Application) -> laravel::Result<()> {
    let html = html(invite("Ana", Some("26/09/2026 às 22:30")))?;

    assert!(ascending(&positions(
        &html,
        &[
            "Você está no beta fechado da VisoCare.",
            "Durante o beta",
            "O que você já pode usar",
            "Como começar",
            "Link alternativo",
        ],
    )));
    assert!(ascending(&positions(
        &html,
        &[
            "Prontuário e pacientes",
            "Procedimentos e fotos",
            "Assinatura eletrônica",
            "Central de documentos",
            "Orçamentos com link público",
            "Agenda integrada ao Google Agenda",
            "Retornos e o dia de hoje",
            "Segurança e privacidade",
        ],
    )));
    assert!(html.contains("sem cartão e sem cobrança"));
    assert!(ascending(&positions(
        &html,
        &[
            "Crie sua conta pelo botão",
            "Cadastre seu primeiro paciente",
            "Siga o tour do app"
        ],
    )));

    Ok(())
}

#[laravel::test]
async fn the_recipient_name_is_escaped(_app: Application) -> laravel::Result<()> {
    let html = html(invite("Ana <b>Souza</b> & Cia", None))?;

    assert!(html.contains("Ana &lt;b&gt;Souza&lt;/b&gt; &amp; Cia"));
    assert!(!html.contains("<b>Souza</b>"));

    Ok(())
}
