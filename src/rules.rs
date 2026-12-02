use laravel::validation::{Field, RuleError, ValidationRule};

use crate::models::ProfessionalCouncil;
use crate::support::identity;

/// A CPF whose check digits verify, however the professional typed it.
pub struct Cpf;

impl ValidationRule for Cpf {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(cpf) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };

        if identity::is_valid(cpf) {
            return Ok(());
        }

        Err(field.reject("O CPF informado não é válido."))
    }
}

/// A registry number for the council selected in the `council` field.
pub struct ProfessionalRegistration;

impl ValidationRule for ProfessionalRegistration {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(registration) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };

        let council = field
            .get("council")
            .and_then(|value| value.as_str().and_then(ProfessionalCouncil::parse));

        if council.is_some_and(|council| council.accepts_registration(registration)) {
            return Ok(());
        }

        Err(field.reject("Informe um registro profissional válido para o conselho selecionado."))
    }
}
