use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

use crate::support::privacy;

pub async fn show() -> Page {
    head::merge(
        Head::new()
            .exact_title("Política de privacidade — VisoCare")
            .description(
                "Como o VisoCare trata os dados de quem entra na lista de espera: controlador, finalidade, base legal, retenção, direitos do titular e contato.",
            )
            .canonical(),
    );

    inertia::render(
        "Privacy",
        props! {
            version => privacy::VERSION,
            controllerName => privacy::CONTROLLER_NAME,
            controllerDocument => privacy::CONTROLLER_DOCUMENT,
            controllerAddress => privacy::CONTROLLER_ADDRESS,
            contactEmail => privacy::CONTACT_EMAIL,
            uninvitedRetentionMonths => privacy::UNINVITED_RETENTION_MONTHS,
            afterInviteExpiryRetentionMonths => privacy::AFTER_INVITE_EXPIRY_RETENTION_MONTHS,
        },
    )
}
