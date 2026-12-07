use laravel::console::{Console, command};

use crate::models::Patient;
use crate::support::identity;

/// List patients whose stored CPF fails check-digit validation.
///
/// Those records predate the rule. They still print and still sign, but the
/// public signing link cannot challenge against a CPF that is not a CPF, so
/// this makes the cleanup a single pass instead of a series of surprises.
/// Read-only, and deliberately across every professional unless `--user`
/// narrows it: it is an operator tool, not a missing tenancy scope.
#[command("patients:audit-cpf")]
pub async fn audit_patient_cpf(
    /// Restrict to one professional by id.
    #[arg(long)]
    user: Option<i64>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let scope = || {
        let query = Patient::query().filter(Patient::deleted_at.is_null());

        match user {
            Some(id) => query.filter(Patient::user_id.eq(id)),
            None => query,
        }
    };

    let failing: Vec<Patient> = scope()
        .with(Patient::user)
        .filter(Patient::cpf.is_not_null() & Patient::cpf.ne(""))
        .order_by(Patient::user_id)
        .order_by(Patient::name)
        .get()
        .await?
        .into_iter()
        .filter(|patient| !patient.cpf.as_deref().is_some_and(identity::is_valid))
        .collect();

    let missing = scope()
        .filter(Patient::cpf.is_null() | Patient::cpf.eq(""))
        .count()
        .await?;

    if failing.is_empty() {
        console.info("Nenhum CPF inválido encontrado.");
    } else {
        console.warn(format!("{} paciente(s) com CPF inválido:", failing.len()));

        console.table(
            ["ID", "Profissional", "Paciente", "CPF em ficha"],
            failing.iter().map(|patient| {
                [
                    patient.id.to_string(),
                    patient
                        .user
                        .as_ref()
                        .map_or_else(|| "—".to_owned(), |user| user.name.clone()),
                    patient.name.clone(),
                    patient.cpf.clone().unwrap_or_default(),
                ]
            }),
        );
    }

    if missing > 0 {
        console.line(format!(
            "{missing} paciente(s) sem CPF — a assinatura por link não poderá conferir a identidade deles."
        ));
    }

    Ok(u8::from(!failing.is_empty()))
}
