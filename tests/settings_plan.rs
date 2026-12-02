use app::models::User;
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_professional_without_a_plan_role_is_on_the_free_plan(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("plan", "Gratuito");

    Ok(())
}

#[laravel::test]
async fn the_pro_role_puts_a_professional_on_the_pro_plan(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    assign_role(&user, "plan_free").await?;
    assign_role(&user, "plan_pro").await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("plan", "Profissional");

    Ok(())
}

#[laravel::test]
async fn beta_testers_stay_on_the_beta_plan(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { beta_tester_at: laravel::now() }).await?;

    assign_role(&user, "plan_pro").await?;

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("plan", "Beta");

    Ok(())
}

async fn assign_role(user: &User, name: &str) -> laravel::Result<()> {
    let role_id = db::table("roles")
        .insert_get_id(
            values! { name: name, guard_name: "web", created_at: laravel::now(), updated_at: laravel::now() },
            "id",
        )
        .await?;

    db::table("model_has_roles")
        .insert(values! { role_id: role_id, model_type: User::MORPH_TYPE, model_id: user.id })
        .await?;

    Ok(())
}
