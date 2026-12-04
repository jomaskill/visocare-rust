use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Patient, User};

#[laravel::query]
pub struct PatientSearch {
    pub busca: Option<String>,
}

#[derive(Serialize)]
pub struct PatientChoice {
    id: i64,
    name: String,
}

/// The patient picker in the scheduling dialogs: the professional's active
/// patients whose name matches, twenty at a time.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(search): Query<PatientSearch>,
) -> laravel::Result<Json<Vec<PatientChoice>>> {
    let term: String = search.busca.unwrap_or_default().trim().chars().take(100).collect();

    let patients = Patient::query()
        .filter(Patient::for_user(&user))
        .filter((!term.is_empty()).then(|| Patient::name_like(&term)))
        .order_by(Patient::name)
        .limit(20)
        .get()
        .await?
        .into_iter()
        .map(|patient| PatientChoice {
            id: patient.id,
            name: patient.name,
        })
        .collect();

    Ok(Json(patients))
}
