use app::models::{
    Patient, PatientFollowUpStatus, PaymentMethod, Procedure, ProcedureCategory, ProcedureReturn, User,
    UserReturnInterval,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

fn procedures_of(patient: &Patient) -> String {
    format!("/patients/{}/procedures", patient.id)
}

async fn only_procedure_of(patient: &Patient) -> laravel::Result<Procedure> {
    let mut procedures = Procedure::query()
        .filter(Procedure::patient_id.eq(patient.id))
        .get()
        .await?;

    assert_eq!(procedures.len(), 1);

    Ok(procedures.remove(0))
}

#[laravel::test]
async fn the_form_opens_with_the_choices(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Souza" }).await?;

    app.get(format!("/patients/{}/procedures/create", patient.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("procedures/Create")
        .equals("patient.name", "Ana Souza")
        .has("today")
        .has_count("categories", 13)
        .equals("categories.0.value", "toxina_botulinica")
        .equals("categories.0.label", "Toxina Botulínica")
        .has_count("paymentMethods", 3)
        .equals("paymentMethods.1.value", "cartao");

    Ok(())
}

#[laravel::test]
async fn the_consent_step_knows_which_categories_have_a_term(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.get(format!("/patients/{}/procedures/create", patient.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("procedures/Create")
        .has_count("agreementCategories", 12)
        .equals("agreementCategories.0", "toxina_botulinica")
        .equals("agreementCategories.11", "lipo_enzimatica");

    Ok(())
}

#[laravel::test]
async fn a_professional_records_a_procedure(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() {
        user: &user,
        follow_up_status: PatientFollowUpStatus::SemInteresse,
    })
    .await?;

    app.post(procedures_of(&patient))
        .acting_as(&user)
        .form([
            ("title", "Preenchimento facial completo"),
            ("category", "lips_filling"),
            ("procedure_date", "2026-04-14"),
            ("price", "2.450,00"),
            ("payment_method", "pix"),
            ("paid", "1"),
            ("description", "1ml de ácido hialurônico"),
        ])
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let procedure = only_procedure_of(&patient).await?;

    assert_eq!(procedure.title, "Preenchimento facial completo");
    assert_eq!(procedure.category, ProcedureCategory::LipsFilling);
    assert_eq!(procedure.procedure_date, civil::date(2026, 4, 14));
    assert_eq!(procedure.price, Some(245_000));
    assert_eq!(procedure.payment_method, Some(PaymentMethod::Pix));
    assert!(procedure.is_paid());
    assert_eq!(procedure.description.as_deref(), Some("1ml de ácido hialurônico"));

    let patient = Patient::find_or_fail(patient.id).await?;

    assert_eq!(patient.follow_up_status, PatientFollowUpStatus::AContatar);

    Ok(())
}

#[laravel::test]
async fn optional_details_may_be_left_blank(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(procedures_of(&patient))
        .acting_as(&user)
        .form([
            ("title", "   "),
            ("category", "toxina_botulinica"),
            ("procedure_date", "2026-04-14"),
            ("price", ""),
            ("payment_method", ""),
            ("description", ""),
        ])
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let procedure = only_procedure_of(&patient).await?;

    assert_eq!(procedure.title, "Toxina Botulínica");
    assert_eq!(procedure.price, None);
    assert_eq!(procedure.payment_method, None);
    assert!(!procedure.is_paid());
    assert_eq!(procedure.description, None);

    Ok(())
}

#[laravel::test]
async fn a_legacy_dot_decimal_price_is_still_read(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(procedures_of(&patient))
        .acting_as(&user)
        .form([
            ("category", "peel"),
            ("procedure_date", "2026-04-14"),
            ("price", "350.00"),
        ])
        .await
        .assert_redirect();

    assert_eq!(only_procedure_of(&patient).await?.price, Some(35_000));

    Ok(())
}

#[laravel::test]
async fn the_details_are_checked(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(procedures_of(&patient))
        .acting_as(&user)
        .form([("category", ""), ("procedure_date", "")])
        .await
        .assert_invalid_messages(&[
            ("category", "Selecione a categoria do procedimento."),
            ("procedure_date", "Informe a data do procedimento."),
        ]);

    app.post(procedures_of(&patient))
        .acting_as(&user)
        .form([
            ("category", "harmonizacao"),
            ("procedure_date", "2026-02-30"),
            ("price", "12,345"),
            ("payment_method", "boleto"),
        ])
        .await
        .assert_invalid_messages(&[
            ("category", "Selecione uma categoria válida."),
            ("procedure_date", "Informe uma data válida."),
            ("price", "O formato do valor para o campo preço é inválido."),
            ("payment_method", "Selecione uma forma de pagamento válida."),
        ]);

    app.post(procedures_of(&patient))
        .acting_as(&user)
        .form([
            ("category", "peel"),
            ("procedure_date", "2026-04-14"),
            ("price", "99.999.999,99"),
        ])
        .await
        .assert_invalid(&["price"]);

    assert_eq!(Procedure::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn only_the_professionals_active_patients_get_procedures(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let someone_elses = Patient::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;

    for patient in [&someone_elses, &archived] {
        app.get(format!("/patients/{}/procedures/create", patient.id))
            .acting_as(&user)
            .await
            .assert_not_found();

        app.post(procedures_of(patient))
            .acting_as(&user)
            .form([("category", "peel"), ("procedure_date", "2026-04-14")])
            .await
            .assert_not_found();
    }

    assert_eq!(Procedure::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;

    app.get(format!("/patients/{}/procedures/create", patient.id))
        .await
        .assert_redirect_to("/login");

    app.post(procedures_of(&patient))
        .form([("category", "peel"), ("procedure_date", "2026-04-14")])
        .await
        .assert_redirect_to("/login");

    assert_eq!(Procedure::query().count().await?, 0);

    Ok(())
}

fn return_step(patient: &Patient, category: &str, procedure_date: &str) -> String {
    format!(
        "/patients/{}/procedures/create?category={category}&procedure_date={procedure_date}",
        patient.id
    )
}

#[laravel::test]
async fn the_return_step_projects_the_built_in_interval(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    let page = app
        .get(return_step(&patient, "toxina_botulinica", "2026-04-14"))
        .acting_as(&user)
        .await
        .assert_inertia();

    page.missing("expectedReturn");

    page.reload_only(&["expectedReturn"])
        .await
        .equals("expectedReturn", "14 de agosto de 2026");

    Ok(())
}

#[laravel::test]
async fn the_return_step_follows_the_professionals_own_intervals(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let colleague = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    create!(UserReturnInterval::factory().weeks(2) { user: &user, category: ProcedureCategory::Peel }).await?;
    create!(UserReturnInterval::factory() {
        user: &colleague,
        category: ProcedureCategory::BotulinumToxin,
        amount: 1,
    })
    .await?;

    for (category, date, expected) in [
        ("peel", "2026-02-22", "8 de março de 2026"),
        ("toxina_botulinica", "2026-04-14", "14 de agosto de 2026"),
    ] {
        app.get(return_step(&patient, category, date))
            .acting_as(&user)
            .await
            .assert_inertia()
            .reload_only(&["expectedReturn"])
            .await
            .equals("expectedReturn", expected);
    }

    Ok(())
}

#[laravel::test]
async fn the_return_step_has_no_date_for_an_untracked_category(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    create!(UserReturnInterval::factory().off() {
        user: &user,
        category: ProcedureCategory::BotulinumToxin,
    })
    .await?;

    for url in [
        return_step(&patient, "other", "2026-04-14"),
        return_step(&patient, "toxina_botulinica", "2026-04-14"),
        return_step(&patient, "toxina_botulinica", ""),
    ] {
        app.get(url)
            .acting_as(&user)
            .await
            .assert_inertia()
            .reload_only(&["expectedReturn"])
            .await
            .equals("expectedReturn", serde_json::Value::Null);
    }

    Ok(())
}

#[laravel::test]
async fn recording_a_procedure_books_no_return(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(procedures_of(&patient))
        .acting_as(&user)
        .form([("category", "toxina_botulinica"), ("procedure_date", "2026-04-14")])
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let procedure = only_procedure_of(&patient).await?;
    let returns = ProcedureReturn::query()
        .filter(ProcedureReturn::procedure_id.eq(procedure.id))
        .get()
        .await?;

    assert!(returns.is_empty());

    Ok(())
}
