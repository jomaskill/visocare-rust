use app::models::{Patient, PaymentMethod, PhotoLabel, Procedure, ProcedureCategory, ProcedurePhoto, User};
use app::support::storage::PHOTOS;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil;

fn procedure_url(procedure: &Procedure) -> String {
    format!("/patients/{}/procedures/{}", procedure.patient_id, procedure.id)
}

fn photo_url(procedure: &Procedure, photo: &ProcedurePhoto) -> String {
    format!("{}/photos/{}", procedure_url(procedure), photo.id)
}

#[laravel::test]
async fn the_form_opens_with_the_procedure_and_its_photos(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user, name: "Ana Souza" }).await?;
    let procedure = create!(Procedure::factory().paid(245_000, PaymentMethod::Pix) {
        patient: &patient,
        title: "Preenchimento labial",
        category: ProcedureCategory::LipsFilling,
        procedure_date: civil::date(2026, 4, 14),
    })
    .await?;
    let before = create!(ProcedurePhoto::factory() { procedure: &procedure, label: PhotoLabel::Before }).await?;
    create!(ProcedurePhoto::factory() { procedure: &procedure, label: PhotoLabel::After }).await?;

    app.get(format!("{}/edit", procedure_url(&procedure)))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("procedures/Edit")
        .equals("patient.name", "Ana Souza")
        .equals("procedure.title", "Preenchimento labial")
        .equals("procedure.category", "lips_filling")
        .equals("procedure.procedure_date", "2026-04-14")
        .equals("procedure.price", "2.450,00")
        .equals("procedure.payment_method", "pix")
        .equals("procedure.paid", true)
        .has_count("photos", 2)
        .equals("photos.0.id", before.id)
        .equals("photos.0.label", "antes")
        .equals("photos.1.name", "Depois")
        .has_count("categories", 13);

    Ok(())
}

#[laravel::test]
async fn a_professional_corrects_a_procedure(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;

    app.put(procedure_url(&procedure))
        .acting_as(&user)
        .form([
            ("title", "  Toxina na testa  "),
            ("category", "toxina_botulinica"),
            ("procedure_date", "2026-03-02"),
            ("price", "1.200,50"),
            ("payment_method", "cartao"),
            ("paid", "1"),
            ("description", "50 unidades"),
        ])
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let procedure = Procedure::find_or_fail(procedure.id).await?;

    assert_eq!(procedure.title, "Toxina na testa");
    assert_eq!(procedure.category, ProcedureCategory::BotulinumToxin);
    assert_eq!(procedure.procedure_date, civil::date(2026, 3, 2));
    assert_eq!(procedure.price, Some(120_050));
    assert_eq!(procedure.payment_method, Some(PaymentMethod::Card));
    assert!(procedure.is_paid());
    assert_eq!(procedure.description.as_deref(), Some("50 unidades"));

    Ok(())
}

#[laravel::test]
async fn a_paid_procedure_keeps_the_day_it_was_paid(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory().paid(50_000, PaymentMethod::Pix) { patient: &patient }).await?;
    let fields = |paid: &'static str| {
        [
            ("title", "Peeling"),
            ("category", "peel"),
            ("procedure_date", "2026-04-14"),
            ("price", "500,00"),
            ("paid", paid),
        ]
    };

    app.put(procedure_url(&procedure))
        .acting_as(&user)
        .form(fields("1"))
        .await
        .assert_redirect();

    let edited = Procedure::find_or_fail(procedure.id).await?;

    assert_eq!(edited.paid_at, procedure.paid_at);
    assert_eq!(edited.payment_method, None);

    app.put(procedure_url(&procedure))
        .acting_as(&user)
        .form(fields("0"))
        .await
        .assert_redirect();

    assert!(!Procedure::find_or_fail(procedure.id).await?.is_paid());

    Ok(())
}

#[laravel::test]
async fn the_details_are_checked(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient, title: "Peeling" }).await?;

    app.put(procedure_url(&procedure))
        .acting_as(&user)
        .form([("title", ""), ("category", ""), ("procedure_date", "")])
        .await
        .assert_invalid_messages(&[
            ("title", "Informe o título do procedimento."),
            ("category", "Selecione a categoria do procedimento."),
            ("procedure_date", "Informe a data do procedimento."),
        ]);

    app.put(procedure_url(&procedure))
        .acting_as(&user)
        .form([("title", "   "), ("category", "peel"), ("procedure_date", "2026-04-14")])
        .await
        .assert_invalid(&["title"]);

    app.put(procedure_url(&procedure))
        .acting_as(&user)
        .form([
            ("title", "Peeling"),
            ("category", "harmonizacao"),
            ("procedure_date", "2026-02-30"),
            ("price", "12,345"),
            ("payment_method", "boleto"),
        ])
        .await
        .assert_invalid(&["category", "procedure_date", "price", "payment_method"]);

    assert_eq!(Procedure::find_or_fail(procedure.id).await?.title, "Peeling");

    Ok(())
}

#[laravel::test]
async fn new_photos_are_added_with_their_labels(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;

    app.put(procedure_url(&procedure))
        .acting_as(&user)
        .form([
            ("title", "Peeling"),
            ("category", "peel"),
            ("procedure_date", "2026-04-14"),
            ("labels[]", "retorno_15d"),
        ])
        .attach("photos[]", Attachment::fake_image("retorno.png", 640, 480))
        .await
        .assert_redirect_to(format!("/patients/{}", patient.id));

    let photo = ProcedurePhoto::query()
        .filter(ProcedurePhoto::procedure_id.eq(procedure.id))
        .first()
        .await?
        .expect("the photo was stored");

    assert_eq!(photo.label, PhotoLabel::FollowUp15Days);
    disk.assert_exists(&photo.storage_path).await;

    Ok(())
}

#[laravel::test]
async fn a_photo_is_removed_with_its_file(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    let photo = create!(ProcedurePhoto::factory() { procedure: &procedure }).await?;
    let kept = create!(ProcedurePhoto::factory() { procedure: &procedure }).await?;

    storage::disk(PHOTOS)?
        .put(&photo.storage_path, b"jpeg".to_vec())
        .await?;

    app.delete(photo_url(&procedure, &photo))
        .acting_as(&user)
        .from(&format!("{}/edit", procedure_url(&procedure)))
        .await
        .assert_redirect_back_without_errors();

    disk.assert_missing(&photo.storage_path).await;
    assert!(ProcedurePhoto::find(photo.id).await?.is_none());
    assert!(ProcedurePhoto::find(kept.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn a_photo_missing_from_storage_is_still_removed(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    let photo = create!(ProcedurePhoto::factory() { procedure: &procedure }).await?;

    app.delete(photo_url(&procedure, &photo))
        .acting_as(&user)
        .await
        .assert_redirect();

    assert!(ProcedurePhoto::find(photo.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn only_the_professionals_procedures_are_edited(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(PHOTOS)?;
    let user = User::factory().create().await?;
    let someone_elses = Procedure::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;
    let archived_procedure = create!(Procedure::factory() { patient: &archived }).await?;

    for procedure in [&someone_elses, &archived_procedure] {
        let photo = create!(ProcedurePhoto::factory() { procedure: procedure }).await?;

        app.get(format!("{}/edit", procedure_url(procedure)))
            .acting_as(&user)
            .await
            .assert_not_found();

        app.put(procedure_url(procedure))
            .acting_as(&user)
            .form([
                ("title", "Outro"),
                ("category", "peel"),
                ("procedure_date", "2026-04-14"),
            ])
            .await
            .assert_not_found();

        app.delete(photo_url(procedure, &photo))
            .acting_as(&user)
            .await
            .assert_not_found();

        assert!(ProcedurePhoto::find(photo.id).await?.is_some());
    }

    let patient = create!(Patient::factory() { user: &user }).await?;
    let mine = create!(Procedure::factory() { patient: &patient }).await?;
    let elsewhere = create!(ProcedurePhoto::factory() { procedure: &someone_elses }).await?;

    app.delete(photo_url(&mine, &elsewhere))
        .acting_as(&user)
        .await
        .assert_not_found();

    assert_eq!(
        Procedure::find_or_fail(someone_elses.id).await?.title,
        someone_elses.title
    );
    assert!(ProcedurePhoto::find(elsewhere.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) -> laravel::Result<()> {
    let procedure = Procedure::factory().create().await?;

    app.get(format!("{}/edit", procedure_url(&procedure)))
        .await
        .assert_redirect_to("/login");

    app.put(procedure_url(&procedure))
        .form([
            ("title", "Outro"),
            ("category", "peel"),
            ("procedure_date", "2026-04-14"),
        ])
        .await
        .assert_redirect_to("/login");

    Ok(())
}
