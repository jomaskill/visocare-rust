use laravel::testing::prelude::*;

fn local_app() -> Application {
    app::testing::configure().with_env("APP_ENV", "local").create()
}

#[laravel::test(app = local_app)]
async fn a_client_can_initialize(app: Application) {
    app.post("/mcp")
        .header("accept", "application/json, text/event-stream")
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1.0" },
            },
        }))
        .await
        .assert_ok()
        .assert_json_path("result.serverInfo.name", "visocare")
        .assert_header_missing("mcp-session-id")
        .assert_header_missing("set-cookie");
}

#[laravel::test(app = local_app)]
async fn whoami_names_the_application_and_no_professional(app: Application) {
    app.post("/mcp")
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-06-18")
        .json(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": { "name": "whoami", "arguments": {} },
        }))
        .await
        .assert_ok()
        .assert_json_path(
            "result.structuredContent.application",
            laravel::config().app.name.as_str(),
        )
        .assert_json_path("result.structuredContent.professional", json!(null));
}

#[laravel::test(app = local_app)]
async fn a_foreign_host_is_refused(app: Application) {
    app.post("/mcp")
        .header("host", "evil.example.com")
        .header("accept", "application/json, text/event-stream")
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }))
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn the_endpoint_exists_only_locally(app: Application) {
    app.post("/mcp").json(json!({})).await.assert_not_found();
}
