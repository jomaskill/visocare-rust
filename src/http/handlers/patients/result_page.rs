use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Patient, ResultPage, ResultPageBlocker, User};
use crate::support::{scheduling, two_factor, whatsapp};

/// The "Meu Resultado" dialog on the patient page: the link as the
/// professional hands it over, or why there can't be one.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultPageProps {
    link: Option<ResultPageLink>,
    blocker: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ResultPageLink {
    url: String,
    /// An inline SVG for the patient to scan in the chair.
    qr_code: String,
    whatsapp_url: Option<String>,
    /// When the patient last got past the identity check.
    last_opened: Option<String>,
}

pub async fn props(patient: &Patient) -> laravel::Result<ResultPageProps> {
    let link = match ResultPage::live_for(patient).await? {
        Some(page) => Some(ResultPageLink {
            qr_code: two_factor::qr_code_svg(&page.url())?,
            whatsapp_url: whatsapp_url(patient, &page),
            last_opened: page.last_opened_at.and_then(super::local_moment),
            url: page.url(),
        }),
        None => None,
    };

    Ok(ResultPageProps {
        link,
        blocker: ResultPageBlocker::of(patient, scheduling::today()?).map(ResultPageBlocker::message),
    })
}

/// It names neither the patient nor a procedure, so a wrong number learns
/// nothing.
fn whatsapp_url(patient: &Patient, page: &ResultPage) -> Option<String> {
    let digits = patient.phone.as_deref().and_then(whatsapp::usable_digits)?;
    let text = format!(
        "Olá! Esta é a sua página particular de acompanhamento. Para abrir, confirme seu CPF e sua data de nascimento: {}",
        page.url()
    );

    Some(whatsapp::url(&digits, &text))
}

/// A link already handed out is kept, so creating twice never breaks it.
pub async fn store(Authenticated(user): Authenticated<User>, patient: Patient) -> laravel::Result<Redirect> {
    abort_unless_allowed(&user, &patient)?;

    db::transaction(async |_| {
        lock(&patient).await?;

        if ResultPage::live_for(&patient).await?.is_none() {
            open_page(&patient).await?;
        }

        Ok(())
    })
    .await?;

    inertia::flash("toast", "Página criada! Compartilhe com o paciente.")?;

    Ok(Redirect::back())
}

/// Trades the link for a new one; the old one stops working at once.
pub async fn update(Authenticated(user): Authenticated<User>, patient: Patient) -> laravel::Result<Redirect> {
    abort_unless_allowed(&user, &patient)?;

    db::transaction(async |_| {
        lock(&patient).await?;
        revoke_live(&patient).await?;
        open_page(&patient).await
    })
    .await?;

    inertia::flash("toast", "Novo link gerado. O anterior não funciona mais.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, patient: Patient) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    revoke_live(&patient).await?;

    inertia::flash("toast", "Página desativada. O link não funciona mais.")?;

    Ok(Redirect::back())
}

fn abort_unless_allowed(user: &User, patient: &Patient) -> laravel::Result<()> {
    laravel::abort_unless(patient.is_active_for(user), 404)?;

    if let Some(blocker) = ResultPageBlocker::of(patient, scheduling::today()?) {
        invalid!(result_page => blocker.message());
    }

    Ok(())
}

/// Two taps at once would otherwise both find no live page.
async fn lock(patient: &Patient) -> laravel::Result<()> {
    Patient::query()
        .filter(Patient::id.eq(patient.id))
        .lock_for_update()
        .first()
        .await?;

    Ok(())
}

async fn open_page(patient: &Patient) -> laravel::Result<()> {
    create!(ResultPage {
        patient: patient,
        token: laravel::str::random(40),
    })
    .await?;

    Ok(())
}

async fn revoke_live(patient: &Patient) -> laravel::Result<()> {
    if let Some(mut page) = ResultPage::live_for(patient).await? {
        update!(page {
            revoked_at: laravel::now(),
        })
        .await?;
    }

    Ok(())
}
