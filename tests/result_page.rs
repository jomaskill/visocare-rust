use app::models::{Patient, PhotoLabel, Procedure, ProcedureCategory, ProcedurePhoto, ResultPage, User};
use app::support::storage::PHOTOS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil;

const CPF: &str = "529.982.247-25";
const OTHER_CPF: &str = "111.444.777-35";
const BIRTH_DATE: &str = "1990-05-17";

fn path(page: &ResultPage) -> String {
    format!("/meu-resultado/{}", page.token)
}

async fn page_of(patient: &Patient) -> laravel::Result<ResultPage> {
    create!(ResultPage::factory() { patient: patient }).await
}

async fn patient() -> laravel::Result<Patient> {
    let user = create!(User::factory() { name: "Dra. Emily Souza" }).await?;

    create!(Patient::factory().challengeable() { user: &user, name: "Marina Prado" }).await
}

async fn identify(app: &Application, page: &ResultPage, cpf: &str, birth_date: &str) -> TestResponse {
    let locked = app.get(path(page)).await;

    app.post(format!("{}/identidade", path(page)))
        .from(&path(page))
        .with_cookies_from(&locked)
        .form([("cpf", cpf), ("birth_date", birth_date)])
        .follow_redirects()
        .await
}

#[laravel::test]
async fn the_locked_page_says_nothing_about_the_patient(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let patient = patient().await?;
    let page = page_of(&patient).await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::BotulinumToxin,
    })
    .await?;
    let photo = create!(ProcedurePhoto::factory() { procedure: &procedure, label: PhotoLabel::Before }).await?;

    app.get(path(&page))
        .await
        .assert_ok()
        .assert_see("noindex")
        .assert_dont_see("Marina Prado")
        .assert_dont_see("Toxina")
        .assert_dont_see(&photo.storage_path)
        .assert_dont_see(CPF)
        .assert_inertia()
        .component("result-pages/Show")
        .equals("step", "identity")
        .equals("professional.name", "Dra. Emily Souza")
        .equals("record", json!(null));

    assert!(ResultPage::find_or_fail(page.id).await?.first_opened_at.is_none());

    Ok(())
}

#[laravel::test]
async fn the_patient_sees_their_photos_and_expected_returns(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    app.travel_to(civil::date(2026, 9, 16).at(10, 0, 0, 0).in_tz("America/Sao_Paulo")?);

    let patient = patient().await?;
    let page = page_of(&patient).await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        title: "Botox 50U glabela",
        description: "Assimetria leve à esquerda",
        category: ProcedureCategory::BotulinumToxin,
        price: 123_456,
        procedure_date: civil::date(2026, 5, 10),
    })
    .await?;
    for label in PhotoLabel::ALL {
        create!(ProcedurePhoto::factory() { procedure: &procedure, label: label }).await?;
    }

    let opened = identify(&app, &page, CPF, BIRTH_DATE).await;

    opened
        .assert_dont_see(CPF)
        .assert_dont_see("50U")
        .assert_dont_see("Assimetria")
        .assert_dont_see("1.234,56")
        .assert_inertia()
        .equals("step", "open")
        .equals("record.patientName", "Marina Prado")
        .has_count("record.procedures", 1)
        .equals("record.procedures.0.name", "Toxina Botulínica")
        .equals("record.procedures.0.date", "10 de maio de 2026")
        .has_count("record.procedures.0.photos", 3)
        .equals("record.procedures.0.photos.0.label", "antes")
        .equals("record.procedures.0.photos.1.label", "depois")
        .equals("record.procedures.0.photos.2.label", "retorno_15d")
        .has_count("record.returns", 1)
        .equals("record.returns.0.date", "10 de setembro de 2026")
        .equals("record.returns.0.due", true);

    let page = ResultPage::find_or_fail(page.id).await?;

    assert!(page.first_opened_at.is_some());
    assert!(page.last_opened_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_wrong_answer_keeps_the_page_locked(app: Application) -> laravel::Result<()> {
    let page = page_of(&patient().await?).await?;

    for (cpf, birth_date) in [(OTHER_CPF, BIRTH_DATE), (CPF, "1985-01-02")] {
        identify(&app, &page, cpf, birth_date)
            .await
            .assert_inertia()
            .equals("step", "identity")
            .equals("record", json!(null))
            .equals("errors.cpf", "Os dados informados não conferem com o cadastro.");
    }

    Ok(())
}

#[laravel::test]
async fn repeated_wrong_answers_lock_the_check(app: Application) -> laravel::Result<()> {
    let page = page_of(&patient().await?).await?;

    for _ in 0..5 {
        identify(&app, &page, OTHER_CPF, BIRTH_DATE).await;
    }

    identify(&app, &page, CPF, BIRTH_DATE)
        .await
        .assert_inertia()
        .equals("step", "identity")
        .equals("record", json!(null));

    Ok(())
}

#[laravel::test]
async fn proving_identity_on_one_page_opens_no_other(app: Application) -> laravel::Result<()> {
    let page = page_of(&patient().await?).await?;
    let other = page_of(&patient().await?).await?;
    let opened = identify(&app, &page, CPF, BIRTH_DATE).await;

    app.get(path(&other))
        .with_cookies_from(&opened)
        .await
        .assert_inertia()
        .equals("step", "identity");

    Ok(())
}

#[laravel::test]
async fn a_record_without_identity_data_never_opens(app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;
    let page = page_of(&patient).await?;

    app.get(path(&page))
        .await
        .assert_inertia()
        .equals("step", "unavailable")
        .equals("record", json!(null));

    app.post(format!("{}/identidade", path(&page)))
        .form([("cpf", CPF), ("birth_date", BIRTH_DATE)])
        .await
        .assert_forbidden();

    Ok(())
}
