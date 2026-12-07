use app::models::{Patient, PatientFactory, User};
use laravel::model::create;
use laravel::testing::prelude::*;

const INVALID_CPF: &str = "123.456.789-00";

fn with_invalid_cpf() -> PatientFactory {
    Patient::factory()
        .with_address()
        .state(|patient, _| patient.cpf(INVALID_CPF))
}

#[laravel::test]
async fn a_clean_set_of_stored_cpfs_exits_successfully(app: Application) -> laravel::Result<()> {
    Patient::factory().with_contract_data().create().await?;

    app.command("patients:audit-cpf")
        .await
        .assert_successful()
        .assert_error_output_contains("Nenhum CPF inválido encontrado.");

    Ok(())
}

#[laravel::test]
async fn an_invalid_stored_cpf_is_listed_and_fails_the_run(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(with_invalid_cpf() { user_id: user.id, name: "Legado Silva" }).await?;
    create!(Patient::factory().challengeable() { user_id: user.id, name: "Valida Souza" }).await?;

    app.command("patients:audit-cpf")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("1 paciente(s) com CPF inválido:")
        .assert_output_contains("Legado Silva")
        .assert_output_contains(&user.name)
        .assert_output_contains(INVALID_CPF)
        .assert_output_missing("Valida Souza");

    Ok(())
}

#[laravel::test]
async fn the_user_option_restricts_the_audit_to_one_professional(app: Application) -> laravel::Result<()> {
    let clean = User::factory().create().await?;
    let other = User::factory().create().await?;
    create!(Patient::factory().with_contract_data() { user_id: clean.id }).await?;
    create!(with_invalid_cpf() { user_id: other.id }).await?;

    app.command(&format!("patients:audit-cpf --user={}", clean.id))
        .await
        .assert_successful()
        .assert_error_output_contains("Nenhum CPF inválido encontrado.");

    app.command(&format!("patients:audit-cpf --user={}", other.id))
        .await
        .assert_exit_code(1);

    Ok(())
}

#[laravel::test]
async fn records_without_a_cpf_are_counted_apart_from_the_failing_ones(app: Application) -> laravel::Result<()> {
    Patient::factory().create().await?;
    create!(Patient::factory() { cpf: "" }).await?;
    let failing = with_invalid_cpf().create().await?;

    app.command("patients:audit-cpf")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("1 paciente(s) com CPF inválido:")
        .assert_output_contains(&failing.name)
        .assert_output_contains(
            "2 paciente(s) sem CPF — a assinatura por link não poderá conferir a identidade deles.",
        );

    Ok(())
}

#[laravel::test]
async fn archived_patients_are_left_out_and_nothing_is_written(app: Application) -> laravel::Result<()> {
    let archived = with_invalid_cpf().archived().create().await?;

    app.command("patients:audit-cpf")
        .await
        .assert_successful()
        .assert_output_missing(&archived.name);

    let unchanged = Patient::query()
        .filter(Patient::id.eq(archived.id))
        .first()
        .await?
        .expect("the patient is still there");

    assert_eq!(unchanged.cpf.as_deref(), Some(INVALID_CPF));
    assert_eq!(unchanged.updated_at, archived.updated_at);

    Ok(())
}
