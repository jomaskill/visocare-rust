//! Sending an invite, and the words and links it travels with, by e-mail or
//! WhatsApp.

use laravel::db;
use laravel::mail;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::mail::InviteLink;
use crate::models::{Invitation, Lead, LeadStatus, User};
use crate::support::legal_time::TIMEZONE;
use crate::support::whatsapp;

/// Who an invite goes to, the PHP `InviteDispatch`. With a lead, the lead is
/// stamped as invited alongside. With an invitation, that row is the one
/// refreshed, as a resend does; otherwise the recipient's latest is.
pub struct Dispatch<'a> {
    pub admin: &'a User,
    pub recipient_name: String,
    pub recipient_email: String,
    pub expiry_hours: i64,
    pub lead: Option<&'a mut Lead>,
    pub invitation: Option<Invitation>,
    pub phone: Option<String>,
}

/// Records the invitation, mints its signed link and e-mails it right away,
/// all in one transaction, so a mail that fails leaves nothing stamped. The
/// recipient's latest invitation is reused, so its id stays the same in every
/// link they get. Returns the link.
pub async fn send(dispatch: Dispatch<'_>) -> laravel::Result<String> {
    let Dispatch {
        admin,
        recipient_name,
        recipient_email,
        expiry_hours,
        mut lead,
        invitation,
        phone,
    } = dispatch;

    if lead.as_ref().is_some_and(|lead| lead.status == LeadStatus::Registered) {
        return Err(laravel::Error::msg("Lead already registered."));
    }

    if recipient_name.chars().count() > 120 {
        return Err(laravel::Error::msg("Recipient name must not exceed 120 characters."));
    }

    if recipient_email.chars().count() > 190 {
        return Err(laravel::Error::msg("Recipient email must not exceed 190 characters."));
    }

    if phone.as_deref().is_some_and(|phone| !is_valid_phone(phone)) {
        return Err(laravel::Error::msg(
            "Phone must be a normalised Brazilian mobile number.",
        ));
    }

    Lead::ensure_invite_expiry(expiry_hours)?;

    db::transaction(async |_| {
        let mut expires_at = laravel::now().plus(expiry_hours.hours()).timestamp();

        if let Some(lead) = lead.as_deref_mut() {
            lead.invite(admin, expiry_hours).await?;
            expires_at = lead.invite_expires_at.unwrap_or(expires_at);
        }

        let invitation = record(
            invitation,
            admin,
            &recipient_name,
            &recipient_email,
            lead.as_deref().map(|lead| lead.id),
            phone.as_deref(),
            expires_at,
        )
        .await?;

        let url = invitation.signed_url()?;

        mail::to(&recipient_email)
            .send(InviteLink::new(&invitation, url.clone())?)
            .await?;

        Ok(url)
    })
    .await
}

async fn record(
    target: Option<Invitation>,
    admin: &User,
    recipient_name: &str,
    recipient_email: &str,
    lead_id: Option<i64>,
    phone: Option<&str>,
    expires_at: Timestamp,
) -> laravel::Result<Invitation> {
    let target = match target {
        Some(invitation) => Some(invitation),
        None => latest_for(recipient_email).await?,
    };

    let Some(mut invitation) = target else {
        return create!(Invitation {
            invited_by_user_id: admin.id,
            lead_id: lead_id,
            recipient_name: recipient_name,
            recipient_email: recipient_email,
            phone: phone,
            sent_at: laravel::now(),
            expires_at: expires_at,
        })
        .await;
    };

    update!(invitation {
        invited_by_user_id: admin.id,
        lead_id: lead_id.or(invitation.lead_id),
        recipient_name: recipient_name,
        phone: phone,
        sent_at: laravel::now(),
        expires_at: expires_at,
    })
    .await?;

    Ok(invitation)
}

async fn latest_for(recipient_email: &str) -> laravel::Result<Option<Invitation>> {
    let email = recipient_email.to_lowercase();

    Invitation::query()
        .filter(db::raw!("lower(recipient_email) = {email}"))
        .order_by(Invitation::sent_at.desc())
        .order_by(Invitation::id.desc())
        .first()
        .await
}

/// The validity an admin picked, in hours. Anything outside the allow-list
/// falls back to 72 hours, as the Livewire modals do.
pub fn expiry_hours(selected: Option<&str>) -> i64 {
    selected
        .and_then(|hours| hours.parse().ok())
        .filter(|hours| Lead::INVITE_EXPIRY_HOURS.contains(hours))
        .unwrap_or(Lead::DEFAULT_INVITE_EXPIRY_HOURS)
}

/// `26/09/2026 às 22:30`, the moment an invite closes, in Brasília time.
pub fn expiry(expires_at: Timestamp) -> laravel::Result<String> {
    Ok(expires_at.in_tz(TIMEZONE)?.strftime("%d/%m/%Y às %H:%M").to_string())
}

/// The note a professional sends with the invite link on WhatsApp.
pub fn whatsapp_message(
    recipient_name: &str,
    invite_url: &str,
    expires_at: Option<Timestamp>,
) -> laravel::Result<String> {
    let expiry = match expires_at {
        Some(expires_at) => format!("\n\n⏳ Seu convite fica disponível até {}.", expiry(expires_at)?),
        None => String::new(),
    };

    Ok(format!(
        "Obrigado por participar da pesquisa! 🙏💕\n\n\
         Olá, {recipient_name}, tudo bem? 😊\n\n\
         Foi um prazer enorme ouvir você. Como forma de agradecimento, sua vaga no beta fechado da VisoCare já está liberada! 🎉\n\n\
         ✨ O que você já pode usar:\n\
         📋 Prontuário e pacientes\n\
         📸 Procedimentos e fotos\n\
         ✍️ Assinatura eletrônica\n\
         📂 Central de documentos\n\
         🧾 Orçamentos com link público\n\
         📅 Agenda e retornos\n\n\
         🎁 Durante o beta, o uso é gratuito e sem cartão.\
         {expiry}\
         \n\n👉 Para criar sua conta, é só acessar:\n{invite_url}\
         \n\nSe tiver qualquer dúvida, fico à disposição por aqui. Será uma alegria ter você com a gente! 🌸"
    ))
}

/// A `wa.me` link with the invite note typed in, addressed to the phone when
/// it can be dialled, or left for the professional to pick a chat otherwise.
pub fn whatsapp_link(
    recipient_name: &str,
    invite_url: &str,
    expires_at: Option<Timestamp>,
    phone: Option<&str>,
) -> laravel::Result<String> {
    let text = whatsapp_message(recipient_name, invite_url, expires_at)?;

    Ok(match phone.and_then(whatsapp::usable_digits) {
        Some(digits) => whatsapp::url(&digits, &text),
        None => whatsapp::text_url(&text),
    })
}

/// The digits an invite stores its phone as, `55` plus DDD and number, from
/// whatever the admin typed. `None` when nothing was typed.
pub fn normalize_phone(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.strip_prefix('0').unwrap_or(&digits);

    match digits.len() {
        0 => None,
        10 | 11 => Some(format!("55{digits}")),
        _ => Some(digits.to_owned()),
    }
}

/// Whether a normalised phone is a Brazilian mobile: `55`, a DDD, then `9`
/// and eight digits.
pub fn is_valid_phone(phone: &str) -> bool {
    let bytes = phone.as_bytes();

    bytes.len() == 13
        && bytes.iter().all(u8::is_ascii_digit)
        && phone.starts_with("55")
        && bytes[2] != b'0'
        && bytes[4] == b'9'
}

/// `(31) 99876-5432` for a stored phone; anything else is shown as stored.
pub fn format_phone(phone: &str) -> String {
    if phone.len() != 13 || !phone.is_ascii() {
        return phone.to_owned();
    }

    format!("({}) {}-{}", &phone[2..4], &phone[4..9], &phone[9..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(moment: &str) -> Timestamp {
        moment.parse().unwrap()
    }

    #[test]
    fn the_expiry_is_written_in_brasilia_time() {
        assert_eq!(expiry(at("2026-09-27T01:30:00Z")).unwrap(), "26/09/2026 às 22:30");
    }

    #[test]
    fn the_message_thanks_greets_and_carries_the_link_and_expiry() {
        let url = "https://viso.test/convite?expires=1&signature=x";
        let message = whatsapp_message("Maria Souza", url, Some(at("2026-09-22T21:00:00Z"))).unwrap();

        assert!(message.starts_with("Obrigado por participar da pesquisa!"));
        assert!(message.contains("Olá, Maria Souza, tudo bem?"));
        assert!(message.contains("beta fechado da VisoCare"));
        assert!(message.contains("O que você já pode usar"));
        assert!(message.contains("Prontuário e pacientes"));
        assert!(message.contains("gratuito e sem cartão"));
        assert!(message.contains("\n\n⏳ Seu convite fica disponível até 22/09/2026 às 18:00."));
        assert!(message.contains(&format!("👉 Para criar sua conta, é só acessar:\n{url}")));
    }

    #[test]
    fn a_message_without_expiry_leaves_the_date_out() {
        let message = whatsapp_message("Maria", "https://viso.test/convite", None).unwrap();

        assert!(!message.contains("disponível até"));
        assert!(message.contains("sem cartão.\n\n👉 Para criar sua conta"));
    }

    #[test]
    fn the_link_addresses_a_known_number() {
        let url = whatsapp_link(
            "Maria",
            "https://viso.test/convite?e=1&s=x",
            None,
            Some("5531998765432"),
        )
        .unwrap();

        assert!(url.starts_with("https://wa.me/5531998765432?text="));
        assert!(url.contains("https%3A%2F%2Fviso.test%2Fconvite%3Fe%3D1%26s%3Dx"));
    }

    #[test]
    fn without_a_number_the_professional_picks_the_chat() {
        let url = whatsapp_link("Maria", "https://viso.test/convite", None, None).unwrap();
        assert!(url.starts_with("https://wa.me/?text=Obrigado"));

        let url = whatsapp_link("Maria", "https://viso.test/convite", None, Some("123")).unwrap();
        assert!(url.starts_with("https://wa.me/?text="));
    }

    #[test]
    fn phones_are_normalised_to_the_stored_shape() {
        assert_eq!(normalize_phone("(31) 99876-5432").as_deref(), Some("5531998765432"));
        assert_eq!(normalize_phone("31998765432").as_deref(), Some("5531998765432"));
        assert_eq!(normalize_phone("5531998765432").as_deref(), Some("5531998765432"));
        assert_eq!(normalize_phone("031998765432").as_deref(), Some("5531998765432"));
        assert_eq!(normalize_phone(""), None);
    }

    #[test]
    fn only_brazilian_mobiles_are_valid() {
        assert!(is_valid_phone("5531998765432"));
        assert!(is_valid_phone("5521987654321"));
        assert!(is_valid_phone("5550992209767"));
        assert!(!is_valid_phone("5512345678901"));
        assert!(!is_valid_phone("553199876543"));
        assert!(!is_valid_phone("5501998765432"));
        assert!(!is_valid_phone(""));
    }

    #[test]
    fn stored_phones_are_formatted_for_people() {
        assert_eq!(format_phone("5531998765432"), "(31) 99876-5432");
        assert_eq!(format_phone("31998765432"), "31998765432");
        assert_eq!(format_phone(""), "");
    }
}
