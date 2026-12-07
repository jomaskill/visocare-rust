use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

#[laravel::test]
async fn a_new_user_has_not_completed_the_tour(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    assert_eq!(User::find_or_fail(user.id).await?.app_tour_completed_at, None);

    Ok(())
}

#[laravel::test]
async fn the_tour_starts_on_its_own_for_a_professional_who_has_not_seen_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("appTourAutoStart", true);

    Ok(())
}

#[laravel::test]
async fn the_tour_does_not_start_on_its_own_once_completed(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { app_tour_completed_at: laravel::now() }).await?;

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("appTourAutoStart", false);

    Ok(())
}

#[laravel::test]
async fn admins_never_get_the_tour(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.get("/admin/users")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("appTourAutoStart", false);

    app.post("/app-tour/completion")
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert_eq!(User::find_or_fail(admin.id).await?.app_tour_completed_at, None);

    Ok(())
}

#[laravel::test]
async fn completing_the_tour_stores_the_moment(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let user = User::factory().create().await?;

    app.post("/app-tour/completion")
        .acting_as(&user)
        .from("/inicio")
        .await
        .assert_redirect_to("/inicio");

    let user = User::find_or_fail(user.id).await?;
    assert_eq!(user.app_tour_completed_at, Some(laravel::now().timestamp()));

    app.get("/inicio")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("appTourAutoStart", false);

    Ok(())
}

#[laravel::test]
async fn completing_the_tour_again_keeps_the_first_moment(app: Application) -> laravel::Result<()> {
    let first = at("2026-06-20T12:00:00Z");
    let user = create!(User::factory() { app_tour_completed_at: first }).await?;

    app.post("/app-tour/completion")
        .acting_as(&user)
        .await
        .assert_redirect();

    assert_eq!(User::find_or_fail(user.id).await?.app_tour_completed_at, Some(first));

    Ok(())
}

#[laravel::test]
async fn guests_cannot_complete_the_tour(app: Application) -> laravel::Result<()> {
    app.post("/app-tour/completion").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn guests_get_no_tour(app: Application) -> laravel::Result<()> {
    app.get("/").await.assert_inertia().equals("appTourAutoStart", false);

    Ok(())
}
