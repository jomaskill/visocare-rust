use laravel::db::AnyTransaction;

// The patients table in its production shape. `cpf` is unbounded because the
// PHP app first added it without a length, so its later `cpf(14)` migration
// found the column already there and skipped.
//
// `deleted_at` is Laravel's soft delete: an archived patient keeps its row
// (and its slug) while the clinic is legally required to hold the records...
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("patients").await? {
        return Ok(());
    }

    tx.schema()
        .create("patients", |table| {
            table.id();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();

            table.string("name");
            table.string("slug").nullable();
            table.string("phone").nullable();
            table.string("cpf").nullable();
            table.date("birth_date").nullable();

            table.string("guardian_name").nullable();
            table.string("guardian_cpf").length(14).nullable();
            table.date("guardian_birth_date").nullable();
            table.string("guardian_relationship").nullable();

            table.string("cep").length(9).nullable();
            table.string("logradouro").length(255).nullable();
            table.string("numero").length(20).nullable();
            table.string("complemento").length(100).nullable();
            table.string("bairro").length(100).nullable();
            table.string("cidade").length(100).nullable();
            table.string("uf").length(2).nullable();

            table.text("notes").nullable();
            table.string("follow_up_status").length(20).default("a_contatar");
            table.date("follow_up_contact_on").nullable();
            table.timestamp("last_contacted_at").nullable();

            table.timestamps();
            table.soft_deletes();
            table.timestamp("anonymised_at").nullable();
            table.foreign_id("archived_by_user_id").nullable().references("users").null_on_delete();

            table.index(["user_id"]);
            table.unique(["user_id", "slug"]);
            table.index(["user_id", "last_contacted_at"]);
        })
        .await
}
