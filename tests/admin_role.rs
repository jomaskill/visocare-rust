use app::models::{AdminPolicy, User};
use laravel::db::{self, col, values};
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_layout_knows_when_an_admin_is_signed_in(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.get("/inicio")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("isAdmin", true);

    Ok(())
}

#[laravel::test]
async fn a_professional_is_not_an_admin(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("isAdmin", false);

    assert!(!user.can(AdminPolicy::access, ()).await?);

    Ok(())
}

#[laravel::test]
async fn only_admins_pass_the_admin_policy(_app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let user = User::factory().create().await?;

    assert!(admin.can(AdminPolicy::access, ()).await?);
    assert!(!user.can(AdminPolicy::access, ()).await?);

    Ok(())
}

#[laravel::test]
async fn admins_share_a_single_admin_role(_app: Application) -> laravel::Result<()> {
    User::factory().admin().create().await?;
    User::factory().admin().create().await?;

    let roles = db::table("roles").filter(col("name").eq("admin")).count().await?;

    assert_eq!(roles, 1);

    Ok(())
}

#[laravel::test]
async fn a_plan_role_does_not_make_a_professional_an_admin(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    assign_role("plan_pro", User::MORPH_TYPE, user.id).await?;

    assert!(!user.is_admin().await?);

    Ok(())
}

#[laravel::test]
async fn the_admin_role_on_another_model_type_does_not_count(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    assign_role("admin", r"App\Models\Team", user.id).await?;

    assert!(!user.is_admin().await?);

    Ok(())
}

async fn assign_role(name: &str, model_type: &str, model_id: i64) -> laravel::Result<()> {
    let role_id = db::table("roles")
        .insert_get_id(
            values! { name: name, guard_name: "web", created_at: laravel::now(), updated_at: laravel::now() },
            "id",
        )
        .await?;

    db::table("model_has_roles")
        .insert(values! { role_id: role_id, model_type: model_type, model_id: model_id })
        .await?;

    Ok(())
}
