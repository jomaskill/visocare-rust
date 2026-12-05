use app::models::{Invitation, User};
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

#[laravel::test]
async fn a_guest_is_sent_to_login(app: Application) {
    app.get("/admin/users").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn a_professional_is_forbidden(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/admin/users").acting_as(&user).await.assert_status(403);

    let target = User::factory().create().await?;

    app.post(format!("/admin/users/{}/suspension", target.id))
        .acting_as(&user)
        .await
        .assert_status(403);
    app.post(format!("/admin/users/{}/beta-tester", target.id))
        .acting_as(&user)
        .await
        .assert_status(403);

    let target = User::find_or_fail(target.id).await?;
    assert!(target.disabled_at.is_none());
    assert!(target.beta_tester_at.is_none());

    Ok(())
}

#[laravel::test]
async fn an_admin_sees_every_user_by_name_with_their_badges(app: Application) -> laravel::Result<()> {
    let admin = create!(User::factory().admin() { name: "Bruna Admin" }).await?;
    create!(User::factory() { name: "Carla Souza", beta_tester_at: laravel::now() }).await?;
    create!(User::factory() { name: "Ana Lima", disabled_at: laravel::now() }).await?;

    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Users")
        .has_count("users", 3)
        .equals("users.0.name", "Ana Lima")
        .equals("users.0.isDisabled", true)
        .equals("users.0.isAdmin", false)
        .equals("users.1.name", "Bruna Admin")
        .equals("users.1.isAdmin", true)
        .equals("users.1.initials", "BA")
        .equals("users.2.name", "Carla Souza")
        .equals("users.2.isBetaTester", true)
        .equals("users.2.isDisabled", false);

    Ok(())
}

#[laravel::test]
async fn row_actions_follow_who_the_admin_may_change(app: Application) -> laravel::Result<()> {
    let admin = create!(User::factory().admin() { name: "A Admin" }).await?;
    create!(User::factory().admin() { name: "B Outro Admin" }).await?;
    create!(User::factory() { name: "C Profissional" }).await?;

    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("users.0.canToggleBetaTester", true)
        .equals("users.0.canToggleDisabled", false)
        .equals("users.1.canToggleBetaTester", false)
        .equals("users.1.canToggleDisabled", false)
        .equals("users.2.canToggleBetaTester", true)
        .equals("users.2.canToggleDisabled", true);

    Ok(())
}

#[laravel::test]
async fn an_admin_disables_and_reenables_a_professional(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let user = User::factory().create().await?;

    app.post(format!("/admin/users/{}/suspension", user.id))
        .acting_as(&admin)
        .from("/admin/users")
        .await
        .assert_redirect_back_without_errors();

    assert!(User::find_or_fail(user.id).await?.disabled_at.is_some());

    app.delete(format!("/admin/users/{}/suspension", user.id))
        .acting_as(&admin)
        .from("/admin/users")
        .await
        .assert_redirect_back_without_errors();

    assert!(User::find_or_fail(user.id).await?.disabled_at.is_none());

    Ok(())
}

#[laravel::test]
async fn no_admin_can_be_disabled(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let other_admin = User::factory().admin().create().await?;

    for target in [&admin, &other_admin] {
        app.post(format!("/admin/users/{}/suspension", target.id))
            .acting_as(&admin)
            .from("/admin/users")
            .await
            .assert_redirect_back_without_errors();

        assert!(User::find_or_fail(target.id).await?.disabled_at.is_none());
    }

    Ok(())
}

#[laravel::test]
async fn an_admin_marks_and_unmarks_a_beta_tester(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let user = User::factory().create().await?;
    assign_role("beta", user.id).await?;

    app.post(format!("/admin/users/{}/beta-tester", user.id))
        .acting_as(&admin)
        .from("/admin/users")
        .await
        .assert_redirect_back_without_errors();

    assert!(User::find_or_fail(user.id).await?.beta_tester_at.is_some());

    app.delete(format!("/admin/users/{}/beta-tester", user.id))
        .acting_as(&admin)
        .from("/admin/users")
        .await
        .assert_redirect_back_without_errors();

    assert!(User::find_or_fail(user.id).await?.beta_tester_at.is_none());

    let beta_roles = db::table("model_has_roles")
        .join("roles", col("roles.id").eq(col("model_has_roles.role_id")))
        .filter(col("roles.name").eq("beta"))
        .filter(col("model_has_roles.model_id").eq(user.id))
        .count()
        .await?;
    assert_eq!(beta_roles, 1);

    Ok(())
}

#[laravel::test]
async fn an_admin_may_mark_themselves_but_not_another_admin(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let other_admin = User::factory().admin().create().await?;

    app.post(format!("/admin/users/{}/beta-tester", admin.id))
        .acting_as(&admin)
        .await;
    app.post(format!("/admin/users/{}/beta-tester", other_admin.id))
        .acting_as(&admin)
        .await;

    assert!(User::find_or_fail(admin.id).await?.beta_tester_at.is_some());
    assert!(User::find_or_fail(other_admin.id).await?.beta_tester_at.is_none());

    Ok(())
}

#[laravel::test]
async fn the_invitation_history_lists_newest_first_in_brasilia_time(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2026-09-20T12:00:00Z"));

    let admin = User::factory().admin().create().await?;
    create!(Invitation::factory() {
        recipient_name: "Convite Antigo",
        sent_at: at("2026-09-01T12:00:00Z"),
        expires_at: at("2026-09-04T12:00:00Z"),
    })
    .await?;
    create!(Invitation::factory() {
        recipient_name: "Maria Souza",
        recipient_email: "maria@exemplo.com.br",
        phone: "5531998765432",
        sent_at: at("2026-09-19T01:30:00Z"),
        expires_at: at("2026-10-19T01:30:00Z"),
    })
    .await?;

    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("invitations.data", 2)
        .equals("invitations.data.0.recipientName", "Maria Souza")
        .equals("invitations.data.0.recipientEmail", "maria@exemplo.com.br")
        .equals("invitations.data.0.phone", "(31) 99876-5432")
        .equals("invitations.data.0.sentAt", "18/09/2026 22:30")
        .equals("invitations.data.0.statusLabel", "Válido")
        .equals("invitations.data.0.isExpired", false)
        .equals("invitations.data.1.recipientName", "Convite Antigo")
        .equals("invitations.data.1.statusLabel", "Expirado");

    Ok(())
}

#[laravel::test]
async fn the_invitation_history_pages_by_25(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    Invitation::factory().count(26).create().await?;

    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("invitations.data", 25);

    app.get("/admin/users?invitationsPage=2")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("invitations.data", 1);

    Ok(())
}

#[laravel::test]
async fn a_disabled_user_cannot_sign_in(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "marina@exemplo.com.br", disabled_at: laravel::now() }).await?;

    app.post("/login")
        .form([("email", "marina@exemplo.com.br"), ("password", "password")])
        .await
        .assert_invalid_messages(&[(
            "email",
            "As credenciais indicadas não coincidem com as registradas no sistema.",
        )])
        .assert_guest();

    Ok(())
}

async fn assign_role(name: &str, user_id: i64) -> laravel::Result<()> {
    let role_id = db::table("roles")
        .insert_get_id(
            values! { name: name, guard_name: "web", created_at: laravel::now(), updated_at: laravel::now() },
            "id",
        )
        .await?;

    db::table("model_has_roles")
        .insert(values! { role_id: role_id, model_type: User::MORPH_TYPE, model_id: user_id })
        .await?;

    Ok(())
}
