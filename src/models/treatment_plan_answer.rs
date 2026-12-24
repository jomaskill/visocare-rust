use laravel::db::{Condition, Json};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{
    Appointment, AppointmentOutcome, Patient, PreferredDay, PreferredPeriod, TreatmentPlan, TreatmentPlanStatus, User,
};

/// What the patient did with the orçamento they were sent: when they opened
/// it and, once they accept, which phases and when they can come.
#[model]
pub struct TreatmentPlanAnswer {
    pub id: i64,
    pub treatment_plan_id: i64,
    pub first_opened_at: Option<Timestamp>,
    pub last_opened_at: Option<Timestamp>,
    pub accepted_at: Option<Timestamp>,
    pub accepted_phases: Option<Json<Vec<i64>>>,
    /// In cents, as the patient saw it: editing the plan later leaves it be.
    pub accepted_total: Option<i32>,
    pub preferred_days: Option<Json<Vec<PreferredDay>>>,
    pub preferred_period: Option<PreferredPeriod>,
    pub note: Option<String>,
    /// The visit booked for it. Calling that visit off, or deleting it, puts
    /// the acceptance back on the waiting list.
    pub appointment_id: Option<i64>,
    pub dismissed_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub treatment_plan: BelongsTo<TreatmentPlan>,
    #[belongs_to]
    pub appointment: BelongsTo<Option<Appointment>>,
}

impl TreatmentPlanAnswer {
    /// Accepted and still waiting for a visit. A plan the professional sent
    /// again or closed is no longer accepted, whatever was answered before.
    pub fn waiting_for(user: &User) -> Condition {
        TreatmentPlanAnswer::accepted_at.is_not_null()
            & TreatmentPlanAnswer::dismissed_at.is_null()
            & (TreatmentPlanAnswer::appointment_id.is_null()
                | TreatmentPlanAnswer::appointment.exists_where(Appointment::outcome.eq(AppointmentOutcome::Cancelado)))
            & TreatmentPlanAnswer::treatment_plan.exists_where(
                TreatmentPlan::for_user(user)
                    & TreatmentPlan::status.eq(TreatmentPlanStatus::Approved)
                    & TreatmentPlan::patient.exists_where(Patient::deleted_at.is_null()),
            )
    }

    /// The plan's answer, started on the first call. Lock the plan first, as
    /// a plan has only one.
    pub async fn of(plan: &TreatmentPlan) -> laravel::Result<Self> {
        let existing = TreatmentPlanAnswer::query()
            .filter(TreatmentPlanAnswer::treatment_plan_id.eq(plan.id))
            .first()
            .await?;

        match existing {
            Some(answer) => Ok(answer),
            None => {
                create!(TreatmentPlanAnswer {
                    treatment_plan_id: plan.id,
                })
                .await
            }
        }
    }

    /// Books the accepted plan, when it is the same professional's and the
    /// visit is for the plan's patient.
    pub async fn book(plan_id: i64, appointment: &Appointment, user: &User) -> laravel::Result<()> {
        let waiting = TreatmentPlanAnswer::query()
            .filter(TreatmentPlanAnswer::treatment_plan_id.eq(plan_id))
            .filter(TreatmentPlanAnswer::waiting_for(user))
            .filter(
                TreatmentPlanAnswer::treatment_plan.exists_where(TreatmentPlan::patient_id.eq(appointment.patient_id)),
            )
            .first()
            .await?;

        if let Some(mut answer) = waiting {
            update!(answer {
                appointment_id: Some(appointment.id),
            })
            .await?;
        }

        Ok(())
    }
}

#[factory(TreatmentPlanAnswer)]
pub struct TreatmentPlanAnswerFactory;

impl TreatmentPlanAnswerFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<TreatmentPlanAnswer> {
        create!(TreatmentPlanAnswer {
            treatment_plan: TreatmentPlan::factory(),
        })
    }

    /// The plan itself must be `Approved` for the acceptance to count.
    pub fn accepted(self) -> Self {
        self.state(|answer, _| {
            answer
                .accepted_at(laravel::now())
                .accepted_phases(vec![1])
                .accepted_total(28_000)
                .preferred_days(vec![PreferredDay::Sex])
                .preferred_period(PreferredPeriod::Tarde)
        })
    }
}
