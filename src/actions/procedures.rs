use laravel::db;
use laravel::model::{create, update};
use laravel::time::civil;
use serde_json::Value;

use crate::actions::scheduling;
use crate::models::{Appointment, Patient, PatientFollowUpStatus, PaymentMethod, Procedure, ProcedureCategory, User};

/// A procedure already performed on a patient.
pub struct Performed {
    /// The category's name when blank.
    pub title: Option<String>,
    pub category: ProcedureCategory,
    pub performed_on: civil::Date,
    pub description: Option<String>,
    /// In cents.
    pub price: Option<i32>,
    pub payment_method: Option<PaymentMethod>,
    pub paid: bool,
    pub markers: Option<Value>,
    /// The visit it was performed at, when it was booked.
    pub appointment_id: Option<i64>,
}

/// Recording a procedure starts the patient's follow-up cycle over and puts
/// it on the agenda, at the visit it came from or as a walk-in.
pub async fn record(
    user: &User,
    patient: &mut Patient,
    performed: Performed,
) -> laravel::Result<(Procedure, Appointment)> {
    laravel::abort_unless(patient.is_active_for(user), 404)?;

    let title = performed
        .title
        .map(|title| title.trim().to_string())
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| performed.category.label().to_string());

    db::transaction(async |_| {
        let procedure = create!(Procedure {
            patient: &*patient,
            title: title,
            category: performed.category,
            description: performed.description,
            price: performed.price,
            payment_method: performed.payment_method,
            paid_at: performed.paid.then(laravel::now),
            procedure_date: performed.performed_on,
            markers: performed.markers,
        })
        .await?;

        update!(patient {
            follow_up_status: PatientFollowUpStatus::AContatar
        })
        .await?;

        // On the heap: transactions this deep take much of a thread's stack.
        let visit = Box::pin(scheduling::link_procedure(
            &procedure,
            patient,
            performed.appointment_id,
            user,
        ))
        .await?;

        Ok((procedure, visit))
    })
    .await
}
