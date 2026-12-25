use app::models::{McpCall, McpCallStatus, McpScope, McpToken, User};
use laravel::model::{create, update};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

fn mcp_app() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://visocare.test")
        .create()
}

async fn send(app: &Application, token: &str, message: serde_json::Value) -> TestResponse {
    app.post("/mcp")
        .header("authorization", format!("Bearer {token}"))
        .header("mcp-protocol-version", "2025-06-18")
        .header("user-agent", "claude-code/test")
        .json(message)
        // After the body, whose method sets an accept header of its own.
        .header("accept", "application/json, text/event-stream")
        .await
}

fn tool_call(name: &str) -> serde_json::Value {
    json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": {} } })
}

async fn only_call() -> laravel::Result<McpCall> {
    assert_eq!(McpCall::query().count().await?, 1);

    McpCall::query().first_or_fail().await
}

#[laravel::test(app = mcp_app)]
async fn a_client_can_initialize_without_a_session(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, token) = McpToken::issue(&user, "MacBook", vec![McpScope::Read]).await?;

    send(
        &app,
        &token,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1.0" },
            },
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.serverInfo.name", "visocare")
    .assert_header_missing("mcp-session-id")
    .assert_header_missing("set-cookie");

    assert_eq!(McpCall::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_call_acts_as_the_owner_of_the_token_and_is_logged(app: Application) -> laravel::Result<()> {
    User::factory().create().await?;
    let user = User::factory().create().await?;
    let (token, plain_text) = McpToken::issue(&user, "MacBook", vec![McpScope::Read]).await?;

    send(&app, &plain_text, tool_call("whoami"))
        .await
        .assert_ok()
        .assert_json_path("result.structuredContent.professional", user.name.clone());

    let call = only_call().await?;

    assert_eq!(call.user_id, Some(user.id));
    assert_eq!(call.mcp_token_id, Some(token.id));
    assert_eq!(call.tool, "whoami");
    assert_eq!(call.status, McpCallStatus::Ok);
    assert_eq!(call.error_code, None);
    assert_eq!(call.user_agent.as_deref(), Some("claude-code/test"));
    assert!(McpToken::find_or_fail(token.id).await?.last_used_at.is_some());

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn an_unknown_tool_is_refused_without_logging_the_name_sent(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, token) = McpToken::issue(&user, "MacBook", vec![McpScope::Read]).await?;

    send(&app, &token, tool_call("Camila Souza"))
        .await
        .assert_ok()
        .assert_json_path("error.message", "This tool does not exist.");

    let call = only_call().await?;

    assert_eq!(call.tool, "unknown");
    assert_eq!(call.status, McpCallStatus::Refused);
    assert_eq!(call.error_code.as_deref(), Some("unknown_tool"));

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_token_that_is_missing_unknown_expired_or_revoked_is_rejected(app: Application) -> laravel::Result<()> {
    app.post("/mcp")
        .json(tool_call("whoami"))
        .await
        .assert_unauthorized()
        .assert_header("www-authenticate", "Bearer");
    send(&app, "visocare_unknown", tool_call("whoami"))
        .await
        .assert_unauthorized();

    let expired = McpToken::hash("expired");
    create!(McpToken::factory().expired() { token_hash: expired }).await?;
    send(&app, "expired", tool_call("whoami")).await.assert_unauthorized();

    let revoked = McpToken::hash("revoked");
    create!(McpToken::factory().revoked() { token_hash: revoked }).await?;
    send(&app, "revoked", tool_call("whoami")).await.assert_unauthorized();

    assert_eq!(McpCall::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn disabling_an_account_stops_its_tokens(app: Application) -> laravel::Result<()> {
    let mut user = User::factory().create().await?;
    let (_, token) = McpToken::issue(&user, "MacBook", vec![McpScope::Read]).await?;
    send(&app, &token, tool_call("whoami")).await.assert_ok();

    update!(user {
        disabled_at: laravel::now()
    })
    .await?;

    send(&app, &token, tool_call("whoami")).await.assert_unauthorized();

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn rejections_are_throttled_without_locking_out_a_valid_token(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, token) = McpToken::issue(&user, "MacBook", vec![McpScope::Read]).await?;

    for _ in 0..20 {
        send(&app, "wrong", tool_call("whoami")).await.assert_unauthorized();
    }

    send(&app, "wrong", tool_call("whoami"))
        .await
        .assert_too_many_requests();
    send(&app, &token, tool_call("whoami")).await.assert_ok();

    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn a_foreign_host_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, token) = McpToken::issue(&user, "MacBook", vec![McpScope::Read]).await?;

    app.post("/mcp")
        .header("host", "evil.example.com")
        .header("authorization", format!("Bearer {token}"))
        .json(tool_call("whoami"))
        .header("accept", "application/json, text/event-stream")
        .await
        .assert_forbidden();

    Ok(())
}

fn app_without_mcp() -> Application {
    app::testing::configure().with_env("MCP_ENABLED", "false").create()
}

#[laravel::test(app = app_without_mcp)]
async fn the_endpoint_does_not_exist_when_turned_off(app: Application) {
    app.post("/mcp").json(json!({})).await.assert_not_found();
}

#[laravel::test]
async fn the_purge_keeps_a_year_of_history(app: Application) -> laravel::Result<()> {
    let months_ago = |months: i64| laravel::now().minus(months.months()).timestamp();

    create!(McpCall::factory() { created_at: months_ago(13) }).await?;
    let recent_call = create!(McpCall::factory() { created_at: months_ago(11) }).await?;

    create!(McpToken::factory() { expires_at: months_ago(13) }).await?;
    create!(McpToken::factory() { revoked_at: months_ago(13) }).await?;
    let recent_token = create!(McpToken::factory() { expires_at: months_ago(11) }).await?;
    let live_token = McpToken::factory().create().await?;

    app.command("mcp:purge").await.assert_successful();

    assert_eq!(McpCall::query().pluck(McpCall::id).await?, [recent_call.id]);
    assert_eq!(
        McpToken::query().order_by(McpToken::id).pluck(McpToken::id).await?,
        [recent_token.id, live_token.id]
    );

    Ok(())
}
