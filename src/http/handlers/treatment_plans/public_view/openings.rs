use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::update;
use laravel::prelude::*;

use super::shared_plan;
use crate::models::{TreatmentPlan, TreatmentPlanAnswer, User};

/// The page reports its own opening once it runs, because WhatsApp fetches
/// the link to draw a preview before the patient ever taps it. The
/// professional looking at their own quote does not count.
pub async fn store(Params(token): Params<String>, viewer: Option<Authenticated<User>>) -> laravel::Result<Redirect> {
    let plan = shared_plan(&token).await?;
    let back = Redirect::to(format!("/orcamento/{token}"));

    if viewer.is_some_and(|Authenticated(user)| plan.is_owned_by(&user)) {
        return Ok(back);
    }

    db::transaction(async |_| {
        TreatmentPlan::query()
            .filter(TreatmentPlan::id.eq(plan.id))
            .lock_for_update()
            .first()
            .await?;

        let mut answer = TreatmentPlanAnswer::of(&plan).await?;
        let now = laravel::now().timestamp();
        let first_opened_at = answer.first_opened_at.unwrap_or(now);

        update!(answer {
            first_opened_at: Some(first_opened_at),
            last_opened_at: Some(now),
        })
        .await
    })
    .await?;

    Ok(back)
}
