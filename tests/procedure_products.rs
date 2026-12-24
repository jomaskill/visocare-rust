use app::models::{Patient, Procedure, ProcedureProduct, ResultPage, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

fn products_of(procedure: &Procedure) -> String {
    format!(
        "/patients/{}/procedures/{}/products",
        procedure.patient_id, procedure.id
    )
}

fn toxin() -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Botox"),
        ("manufacturer", "Allergan"),
        ("lot", " c1234 ab "),
        ("expires_on", "2027-12-31"),
        ("amount", "20 U"),
        ("region", "Glabela"),
    ]
}

async fn procedure_of(user: &User, name: &str) -> laravel::Result<Procedure> {
    let patient = create!(Patient::factory().challengeable() { user: user, name: name }).await?;

    create!(Procedure::factory() { patient: &patient, procedure_date: civil::date(2026, 9, 10) }).await
}

#[laravel::test]
async fn a_product_is_recorded_edited_and_removed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let procedure = procedure_of(&user, "Ana Costa").await?;
    let record = format!("/patients/{}", procedure.patient_id);

    app.post(products_of(&procedure))
        .acting_as(&user)
        .from(&record)
        .form(toxin())
        .await
        .assert_redirect_back_without_errors();

    app.get(&record)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("procedures.0.products.0.name", "Botox")
        .equals("procedures.0.products.0.lot", "C1234AB")
        .equals("procedures.0.products.0.expiryLabel", "31/12/2027")
        .has_count("recentProducts", 1);

    let product = ProcedureProduct::query().first_or_fail().await?;
    let path = format!("{}/{}", products_of(&procedure), product.id);
    let mut changed = toxin();
    changed.retain(|(field, _)| *field != "amount");
    changed.push(("amount", "24 U"));

    app.put(&path).acting_as(&user).form(changed).await.assert_redirect();
    assert_eq!(ProcedureProduct::find_or_fail(product.id).await?.amount, "24 U");

    app.delete(&path).acting_as(&user).await.assert_redirect();
    assert_eq!(ProcedureProduct::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_product_needs_a_name_a_lot_and_an_amount(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let procedure = procedure_of(&user, "Ana Costa").await?;

    app.post(products_of(&procedure))
        .acting_as(&user)
        .from("/patients")
        .form([("region", "Glabela")])
        .await
        .assert_invalid(&["name", "lot", "amount"]);

    Ok(())
}

#[laravel::test]
async fn another_professional_reaches_no_product(app: Application) -> laravel::Result<()> {
    let procedure = procedure_of(&User::factory().create().await?, "Ana Costa").await?;
    let product = create!(ProcedureProduct::factory() { procedure: &procedure }).await?;
    let stranger = User::factory().create().await?;
    let path = format!("{}/{}", products_of(&procedure), product.id);

    app.post(products_of(&procedure))
        .acting_as(&stranger)
        .form(toxin())
        .await
        .assert_not_found();
    app.put(&path)
        .acting_as(&stranger)
        .form(toxin())
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&stranger).await.assert_not_found();
    app.get("/lots?lote=C1234AB")
        .acting_as(&stranger)
        .await
        .assert_inertia()
        .has_count("recipients", 0);

    Ok(())
}

#[laravel::test]
async fn a_lot_search_finds_everyone_who_received_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let ana = procedure_of(&user, "Ana Costa").await?;
    let archived = create!(Patient::factory().archived() { user: &user, name: "Bia Lima" }).await?;
    let bia = create!(Procedure::factory() { patient: &archived }).await?;
    let other = procedure_of(&user, "Carla Dias").await?;

    create!(ProcedureProduct::factory() { procedure: &ana }).await?;
    create!(ProcedureProduct::factory() { procedure: &bia }).await?;
    create!(ProcedureProduct::factory() { procedure: &other, lot: "Z999" }).await?;

    app.get("/lots?lote=c1234ab")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("lots/Index")
        .has_count("recipients", 2)
        .equals("recipients.0.patientName", "Bia Lima")
        .equals("recipients.0.archived", true)
        .equals("recipients.1.patientName", "Ana Costa")
        .equals("recipients.1.archived", false);

    app.get("/lots")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("recipients", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_patient_carries_the_products_on_their_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let procedure = procedure_of(&user, "Ana Costa").await?;
    create!(ProcedureProduct::factory() { procedure: &procedure, region: "Glabela" }).await?;
    let page = create!(ResultPage::factory() { patient_id: procedure.patient_id }).await?;
    let link = format!("/meu-resultado/{}", page.token);
    let locked = app.get(&link).await;

    locked.assert_dont_see("C1234AB");

    app.post(format!("{link}/identidade"))
        .from(&link)
        .with_cookies_from(&locked)
        .form([("cpf", "529.982.247-25"), ("birth_date", "1990-05-17")])
        .follow_redirects()
        .await
        .assert_inertia()
        .equals("record.procedures.0.products.0.lot", "C1234AB")
        .equals("record.procedures.0.products.0.region", "Glabela");

    Ok(())
}
