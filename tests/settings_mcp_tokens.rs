use app::models::{McpScope, McpToken, User};
use laravel::model::create;
use laravel::testing::prelude::*;

fn mcp_app() -> Application {
    app::testing::configure().with_env("MCP_ENABLED", "true").create()
}

#[laravel::test(app = mcp_app)]
async fn a_new_token_is_shown_once_and_stored_only_as_a_hash(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let response = app
        .post("/settings/mcp-tokens")
        .acting_as(&user)
        .json(json!({ "name": "MacBook", "can_write": false, "password": "password" }))
        .await;
    response.assert_ok();

    let body = response.json();
    let plain_text = body["token"].as_str().expect("the token");
    let token = McpToken::query().first_or_fail().await?;

    assert!(plain_text.starts_with(McpToken::PREFIX));
    assert_eq!(token.user_id, user.id);
    assert_eq!(token.token_hash, McpToken::hash(plain_text));
    assert!(plain_text.ends_with(&token.token_hint));
    assert!(token.allows(McpScope::Read));
    assert!(!token.allows(McpScope::Write));
    assert!(token.is_usable());

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_dont_see(plain_text)
        .assert_dont_see(&token.token_hash)
        .assert_inertia()
        .equals("claude.available", true)
        .equals("claude.tokens.0.name", "MacBook")
        .equals("claude.tokens.0.canWrite", false);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn write_access_has_to_be_asked_for(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/mcp-tokens")
        .acting_as(&user)
        .json(json!({ "name": "MacBook", "can_write": true, "password": "password" }))
        .await
        .assert_ok();

    assert!(McpToken::query().first_or_fail().await?.allows(McpScope::Write));

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn creating_a_token_needs_a_name_and_the_right_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/mcp-tokens")
        .acting_as(&user)
        .json(json!({ "name": "", "password": "errada" }))
        .await
        .assert_invalid(&["name", "password"]);

    assert_eq!(McpToken::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_professional_revokes_only_their_own_tokens(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let own = create!(McpToken::factory() { user: &user }).await?;
    let other = McpToken::factory().create().await?;

    app.delete(format!("/settings/mcp-tokens/{}", other.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.delete(format!("/settings/mcp-tokens/{}", own.id))
        .acting_as(&user)
        .from("/settings")
        .await
        .assert_redirect_back_without_errors();

    assert!(McpToken::find_or_fail(own.id).await?.revoked_at.is_some());
    assert!(McpToken::find_or_fail(other.id).await?.revoked_at.is_none());

    app.get("/settings")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("claude.tokens", json!([]));

    Ok(())
}

#[laravel::test]
async fn no_token_is_issued_while_the_feature_is_off(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/mcp-tokens")
        .acting_as(&user)
        .json(json!({ "name": "MacBook", "password": "password" }))
        .await
        .assert_not_found();

    assert_eq!(McpToken::query().count().await?, 0);

    Ok(())
}
