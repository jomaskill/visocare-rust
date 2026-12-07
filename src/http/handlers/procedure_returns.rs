use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil;
use serde::Serialize;

use crate::models::{Patient, Procedure, ProcedureReturn, User};
use crate::support::dates;

/// A follow-up visit logged on a procedure, both when adding one and when
/// editing it.
#[laravel::input]
#[validate(authenticated)]
pub struct ReturnVisit {
    #[validate(
        required.message("Informe a data do retorno."),
        invalid = "Informe uma data válida.",
    )]
    pub return_date: civil::Date,
    #[validate(max_length(1000).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub notes: Option<String>,
}

/// A logged return as the procedure's panel on the patient page shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnEntry {
    id: i64,
    date: String,
    return_date: String,
    notes: Option<String>,
}

/// Soonest first, as the PHP relation orders them.
pub fn entries(returns: &[ProcedureReturn]) -> Vec<ReturnEntry> {
    let mut ordered: Vec<_> = returns.iter().collect();
    ordered.sort_by_key(|visit| (visit.return_date, visit.id));

    ordered
        .into_iter()
        .map(|visit| ReturnEntry {
            id: visit.id,
            date: written(visit.return_date),
            return_date: visit.return_date.to_string(),
            notes: visit.notes.clone(),
        })
        .collect()
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    procedure: Procedure,
    Valid(input): Valid<ReturnVisit>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user) && procedure.patient_id == patient.id, 404)?;

    create!(ProcedureReturn {
        procedure: &procedure,
        return_date: input.return_date,
        notes: input.notes,
    })
    .await?;

    inertia::flash("toast", "Retorno registrado!")?;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    procedure: Procedure,
    mut visit: ProcedureReturn,
    Valid(input): Valid<ReturnVisit>,
) -> laravel::Result<Redirect> {
    authorize(&user, &patient, &procedure, &visit)?;

    update!(visit {
        return_date: input.return_date,
        notes: input.notes,
    })
    .await?;

    inertia::flash("toast", "Retorno atualizado.")?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    procedure: Procedure,
    visit: ProcedureReturn,
) -> laravel::Result<Redirect> {
    authorize(&user, &patient, &procedure, &visit)?;

    visit.delete().await?;

    inertia::flash("toast", "Retorno removido.")?;

    Ok(Redirect::back())
}

fn authorize(user: &User, patient: &Patient, procedure: &Procedure, visit: &ProcedureReturn) -> laravel::Result<()> {
    laravel::abort_unless(
        patient.is_active_for(user) && procedure.patient_id == patient.id && visit.procedure_id == procedure.id,
        404,
    )
}

/// `10 de mai de 2026`, Carbon's `d \d\e M \d\e Y` in Portuguese.
fn written(date: civil::Date) -> String {
    let short = dates::short(date);
    let month = short.split_once(' ').map_or("", |(_, month)| month);

    format!("{:02} de {month} de {}", date.day(), date.year())
}
