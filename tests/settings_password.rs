use app::models::User;
use laravel::hash;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_professional_changes_their_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/settings/password")
        .acting_as(&user)
        .from("/settings")
        .form([
            ("current_password", "password"),
            ("password", "NovaSenha2026"),
            ("password_confirmation", "NovaSenha2026"),
        ])
        .await
        .assert_redirect_back_without_errors();

    let user = User::find_or_fail(user.id).await?;

    assert!(hash::check("NovaSenha2026", &user.password).await);

    Ok(())
}

#[laravel::test]
async fn the_current_password_must_match(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", "errada"),
            ("password", "NovaSenha2026"),
            ("password_confirmation", "NovaSenha2026"),
        ])
        .await
        .assert_invalid(&["current_password"])
        .assert_valid(&["password"]);

    let user = User::find_or_fail(user.id).await?;

    assert!(hash::check("password", &user.password).await);

    Ok(())
}

#[laravel::test]
async fn a_weak_password_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for weak in ["Curta1", "semmaiusculas2026", "SEMMINUSCULAS2026", "SemNumerosAqui"] {
        app.put("/settings/password")
            .acting_as(&user)
            .form([
                ("current_password", "password"),
                ("password", weak),
                ("password_confirmation", weak),
            ])
            .await
            .assert_invalid(&["password"]);
    }

    Ok(())
}

#[laravel::test]
async fn the_confirmation_must_match(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", "password"),
            ("password", "NovaSenha2026"),
            ("password_confirmation", "OutraSenha2026"),
        ])
        .await
        .assert_invalid(&["password"]);

    Ok(())
}

#[laravel::test]
async fn guests_cannot_change_a_password(app: Application) {
    app.put("/settings/password")
        .form([
            ("current_password", "password"),
            ("password", "NovaSenha2026"),
            ("password_confirmation", "NovaSenha2026"),
        ])
        .await
        .assert_redirect_to("/login");
}
