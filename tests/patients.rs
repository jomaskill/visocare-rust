use app::models::{Patient, PatientContact, PatientFollowUpStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

#[laravel::test]
async fn a_professional_only_sees_their_own_active_patients(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mine = create!(Patient::factory() { user: &user }).await?;
    create!(Patient::factory().archived() { user: &user }).await?;
    Patient::factory().create().await?;

    let patients = Patient::query().filter(Patient::for_user(&user)).get().await?;

    assert_eq!(patients.iter().map(|patient| patient.id).collect::<Vec<_>>(), [mine.id]);

    Ok(())
}

#[laravel::test]
async fn the_name_search_ignores_case_and_wildcards(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let ana = create!(Patient::factory() { user: &user, name: "Ana Souza" }).await?;
    create!(Patient::factory() { user: &user, name: "Bruna Lima" }).await?;

    let found = Patient::query()
        .filter(Patient::for_user(&user) & Patient::name_like("souza"))
        .get()
        .await?;

    assert_eq!(found.iter().map(|patient| patient.id).collect::<Vec<_>>(), [ana.id]);

    let wildcard = Patient::query()
        .filter(Patient::for_user(&user) & Patient::name_like("%"))
        .count()
        .await?;

    assert_eq!(wildcard, 0);

    Ok(())
}

#[laravel::test]
async fn slugs_are_unique_per_professional_and_archived_patients_keep_theirs(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    assert_eq!(Patient::unique_slug("José Silva", &user, None).await?, "jose-silva");

    let archived = create!(Patient::factory().archived() { user: &user, slug: "jose-silva" }).await?;

    assert_eq!(Patient::unique_slug("José Silva", &user, None).await?, "jose-silva-2");
    assert_eq!(
        Patient::unique_slug("José Silva", &user, Some(archived.id)).await?,
        "jose-silva"
    );

    let someone_else = User::factory().create().await?;

    assert_eq!(
        Patient::unique_slug("José Silva", &someone_else, None).await?,
        "jose-silva"
    );

    Ok(())
}

#[laravel::test]
async fn a_new_patient_starts_waiting_to_be_contacted(_app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;
    let patient = Patient::find_or_fail(patient.id).await?;

    assert_eq!(patient.follow_up_status, PatientFollowUpStatus::AContatar);
    assert!(!patient.is_archived());

    Ok(())
}

#[laravel::test]
async fn the_address_is_formatted_for_documents(_app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().with_address().create().await?;

    assert_eq!(
        patient.full_address().as_deref(),
        Some("Rua das Flores, 123, Apto 4 — Centro, São Paulo/SP, CEP 01001-000"),
    );

    let without = Patient::factory().create().await?;

    assert_eq!(without.full_address(), None);

    Ok(())
}

#[laravel::test]
async fn contract_and_challenge_data_report_what_is_missing(_app: Application) -> laravel::Result<()> {
    let bare = Patient::factory().create().await?;

    assert_eq!(
        bare.missing_contract_fields(),
        ["cpf", "cep", "logradouro", "numero", "bairro", "cidade", "uf"],
    );
    assert_eq!(bare.missing_challenge_fields(), ["cpf", "birth_date"]);

    let ready = Patient::factory().challengeable().create().await?;

    assert!(ready.has_contract_data());
    assert!(ready.can_be_challenged());

    Ok(())
}

#[laravel::test]
async fn age_is_counted_on_the_day_asked(_app: Application) -> laravel::Result<()> {
    let patient = create!(Patient::factory() { birth_date: civil::date(2008, 6, 10) }).await?;

    assert_eq!(patient.age_at(civil::date(2026, 6, 9)), Some(17));
    assert!(patient.is_minor_at(civil::date(2026, 6, 9)));
    assert_eq!(patient.age_at(civil::date(2026, 6, 10)), Some(18));
    assert!(!patient.is_minor_at(civil::date(2026, 6, 10)));

    let unknown = Patient::factory().create().await?;

    assert!(!unknown.is_minor_at(civil::date(2026, 6, 10)));

    Ok(())
}

#[laravel::test]
async fn contacts_belong_to_their_patient(_app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;
    create!(PatientContact::factory() { patient: &patient }).await?;
    create!(PatientContact::factory() { patient: &patient }).await?;
    PatientContact::factory().create().await?;

    assert_eq!(patient.contacts().count().await?, 2);

    Ok(())
}
