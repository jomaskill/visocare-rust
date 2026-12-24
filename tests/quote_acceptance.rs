use app::models::{
    Appointment, Patient, PreferredDay, PreferredPeriod, TreatmentPlan, TreatmentPlanAnswer, TreatmentPlanStatus, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;
use serde_json::json;

const TOKEN: &str = "aB3dE5gH7jK9mN1pQ3sT5vW7yZ9bC1dF";
const LINK: &str = "/orcamento/aB3dE5gH7jK9mN1pQ3sT5vW7yZ9bC1dF";

/// Phase 1 costs R$ 280,00 and phase 2 costs R$ 1.800,00.
async fn sent_plan(app: &Application) -> laravel::Result<(User, TreatmentPlan)> {
    app.travel_to(civil::date(2026, 9, 16).at(10, 0, 0, 0).in_tz("America/Sao_Paulo")?);

    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Maria Silva" }).await?;
    let plan = create!(TreatmentPlan::factory() {
        patient: &patient,
        user: &user,
        title: "Plano Facial",
        markers: json!([
            { "id": "p2", "x": 60.0, "y": 40.0, "label": "Preenchimento", "unit": "ml", "quantity": 1.5, "unit_price": 120000, "phase": 2 },
            { "id": "p1", "x": 50.0, "y": 50.0, "label": "Botox", "unit": "unidade", "quantity": 10, "unit_price": 2800, "phase": 1 },
        ]),
        total_price: 208_000,
        status: TreatmentPlanStatus::Sent,
        public_token: TOKEN,
    })
    .await?;

    Ok((user, plan))
}

fn acceptance(phases: &[&'static str], seen_total: &'static str) -> Vec<(&'static str, &'static str)> {
    let mut form = vec![
        ("seen_total", seen_total),
        ("preferred_days[]", "sex"),
        ("preferred_period", "tarde"),
        ("note", "Depois das 15h"),
    ];
    form.extend(phases.iter().map(|phase| ("phases[]", *phase)));

    form
}

async fn answer_of(plan: &TreatmentPlan) -> laravel::Result<Option<TreatmentPlanAnswer>> {
    TreatmentPlanAnswer::query()
        .filter(TreatmentPlanAnswer::treatment_plan_id.eq(plan.id))
        .first()
        .await
}

#[laravel::test]
async fn accepting_some_phases_puts_the_quote_on_the_dashboard(app: Application) -> laravel::Result<()> {
    let (user, plan) = sent_plan(&app).await?;

    app.get(LINK)
        .await
        .assert_inertia()
        .equals("canAccept", true)
        .equals("phases.0.totalCents", 28_000)
        .equals("accepted", json!(null));

    app.post(format!("{LINK}/aceite"))
        .from(LINK)
        .form(acceptance(&["1"], "28000"))
        .follow_redirects()
        .await
        .assert_inertia()
        .equals("canAccept", false)
        .equals("accepted.summary", "Fase 1 · R$ 280,00")
        .equals("accepted.bookedFor", json!(null));

    let answer = answer_of(&plan).await?.expect("an answer");

    assert_eq!(answer.accepted_total, Some(28_000));
    assert_eq!(answer.preferred_days.as_deref(), Some(&vec![PreferredDay::Sex]));
    assert_eq!(answer.preferred_period, Some(PreferredPeriod::Tarde));
    assert_eq!(
        TreatmentPlan::find_or_fail(plan.id).await?.status,
        TreatmentPlanStatus::Approved
    );

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("acceptedQuotes", 1)
        .equals("acceptedQuotes.0.patientName", "Maria Silva")
        .equals("acceptedQuotes.0.planId", plan.id)
        .equals("acceptedQuotes.0.summary", "Fase 1 · R$ 280,00")
        .equals("acceptedQuotes.0.preference", "Sex · Tarde")
        .equals("acceptedQuotes.0.note", "Depois das 15h");

    app.get("/inicio")
        .acting_as(&User::factory().create().await?)
        .await
        .assert_inertia()
        .has_count("acceptedQuotes", 0);

    Ok(())
}

#[laravel::test]
async fn a_quote_that_changed_or_closed_cannot_be_accepted(app: Application) -> laravel::Result<()> {
    let (_, mut plan) = sent_plan(&app).await?;

    for form in [
        acceptance(&["1", "2"], "28000"),
        acceptance(&[], "0"),
        acceptance(&["9"], "0"),
    ] {
        app.post(format!("{LINK}/aceite"))
            .from(LINK)
            .form(form)
            .await
            .assert_invalid(&["phases"]);
    }

    laravel::model::update!(plan {
        status: TreatmentPlanStatus::Rejected
    })
    .await?;

    app.post(format!("{LINK}/aceite"))
        .from(LINK)
        .form(acceptance(&["1"], "28000"))
        .await
        .assert_invalid(&["phases"]);

    assert!(answer_of(&plan).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn booking_the_quote_clears_it_and_cancelling_brings_it_back(app: Application) -> laravel::Result<()> {
    let (user, plan) = sent_plan(&app).await?;

    app.post(format!("{LINK}/aceite"))
        .form(acceptance(&["1", "2"], "208000"))
        .await
        .assert_redirect();
    app.post("/appointments")
        .acting_as(&user)
        .form([
            ("patient_id", plan.patient_id.to_string()),
            ("scheduled_on", "2026-09-21".to_owned()),
            ("starts_at", "14:30".to_owned()),
            ("duration_minutes", "60".to_owned()),
            ("visit_type", "procedimento".to_owned()),
            ("treatment_plan_id", plan.id.to_string()),
        ])
        .await
        .assert_redirect();

    let appointment = Appointment::query().first_or_fail().await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("acceptedQuotes", 0);
    app.get(LINK)
        .await
        .assert_inertia()
        .equals("accepted.summary", "Fases 1 e 2 · R$ 2.080,00")
        .equals("accepted.bookedFor", "21 de setembro de 2026");

    app.post(format!("/appointments/{}/outcome", appointment.id))
        .acting_as(&user)
        .form([("outcome", "cancelado")])
        .await
        .assert_redirect();

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("acceptedQuotes", 1);

    Ok(())
}

#[laravel::test]
async fn only_the_patients_own_opening_is_recorded(app: Application) -> laravel::Result<()> {
    let (user, plan) = sent_plan(&app).await?;

    app.get(LINK).await.assert_ok();
    app.post(format!("{LINK}/abertura"))
        .acting_as(&user)
        .await
        .assert_redirect();
    assert!(answer_of(&plan).await?.is_none());

    app.get("/treatment-plans")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("plans.data.0.activity", "Ainda não aberto");

    app.post(format!("{LINK}/abertura")).await.assert_redirect();

    app.get("/treatment-plans")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("plans.data.0.activity", "Aberto em 16 set, sem resposta");

    Ok(())
}

#[laravel::test]
async fn only_the_plans_professional_dismisses_an_acceptance(app: Application) -> laravel::Result<()> {
    let (user, plan) = sent_plan(&app).await?;

    app.post(format!("{LINK}/aceite"))
        .form(acceptance(&["1"], "28000"))
        .await
        .assert_redirect();

    let path = format!("/accepted-quotes/{}", answer_of(&plan).await?.expect("an answer").id);

    app.delete(&path)
        .acting_as(&User::factory().create().await?)
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&user).await.assert_redirect();
    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("acceptedQuotes", 0);

    Ok(())
}
