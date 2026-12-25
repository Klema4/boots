use super::*;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

#[derive(Default)]
pub struct Fake {
    pub base: Mutex<String>,
    pub initialized: AtomicUsize,
    pub called: AtomicUsize,
    pub refreshed: AtomicUsize,
    /// Changing the session id makes the server forget the old one.
    pub session: AtomicUsize,
}

/// A small MCP server with its own sign-in, as described by the MCP authorization spec.
pub async fn fake_server() -> (String, Arc<Fake>) {
    let fake = Arc::new(Fake::default());
    let app = Router::new()
        .route("/mcp", post(rpc))
        .route("/.well-known/oauth-protected-resource/mcp", get(resource))
        .route("/.well-known/oauth-authorization-server", get(server))
        .route("/register", post(register))
        .route("/token", post(token))
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    *fake.base.lock().unwrap() = base.clone();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, fake)
}

type Shared = State<Arc<Fake>>;

async fn resource(State(fake): Shared) -> Json<Value> {
    let base = fake.base.lock().unwrap().clone();
    Json(json!({
        "resource": format!("{base}/mcp"),
        "authorization_servers": [base],
        "scopes_supported": ["read", "write"]
    }))
}

async fn server(State(fake): Shared) -> Json<Value> {
    let base = fake.base.lock().unwrap().clone();
    Json(json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/authorize?tenant=1"),
        "token_endpoint": format!("{base}/token"),
        "registration_endpoint": format!("{base}/register"),
        "token_endpoint_auth_methods_supported": ["none"],
        "code_challenge_methods_supported": ["S256"]
    }))
}

async fn register(Json(body): Json<Value>) -> (StatusCode, Json<Value>) {
    assert_eq!(body["token_endpoint_auth_method"], "none");
    (StatusCode::CREATED, Json(json!({ "client_id": "client-1" })))
}

async fn token(State(fake): Shared, Form(form): Form<HashMap<String, String>>) -> Response {
    assert_eq!(form["client_id"], "client-1");
    assert!(form["resource"].ends_with("/mcp"));
    match form["grant_type"].as_str() {
        "authorization_code" => {
            assert_eq!(form["code"], "code-1");
            assert!(form["code_verifier"].len() >= 43);
            Json(json!({
                "access_token": "good", "refresh_token": "refresh-0", "expires_in": 3600
            }))
            .into_response()
        }
        // Each refresh token works once, like in most real services.
        _ if form["refresh_token"] == format!("refresh-{}", fake.refreshed.load(SeqCst)) => {
            tokio::time::sleep(Duration::from_millis(30)).await;
            let next = fake.refreshed.fetch_add(1, SeqCst) + 1;
            Json(json!({
                "access_token": "good", "refresh_token": format!("refresh-{next}"),
                "expires_in": 3600
            }))
            .into_response()
        }
        _ => (StatusCode::BAD_REQUEST, Json(json!({ "error": "invalid_grant" }))).into_response(),
    }
}

async fn rpc(State(fake): Shared, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let base = fake.base.lock().unwrap().clone();
    if headers.get(header::AUTHORIZATION).is_none_or(|v| v != "Bearer good") {
        let challenge = format!(
            "Bearer resource_metadata=\"{base}/.well-known/oauth-protected-resource/mcp\""
        );
        return (StatusCode::UNAUTHORIZED, [(header::WWW_AUTHENTICATE, challenge)]).into_response();
    }
    let session = format!("s{}", fake.session.load(SeqCst));
    let method = body["method"].as_str().unwrap();
    if method != "initialize" && headers.get("mcp-session-id").is_none_or(|v| *v != *session) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let reply = |result: Value| json!({ "jsonrpc": "2.0", "id": body["id"], "result": result });
    match method {
        "initialize" => {
            fake.initialized.fetch_add(1, SeqCst);
            let body = reply(json!({ "serverInfo": { "name": "Fake" } }));
            ([("mcp-session-id", session)], Json(body)).into_response()
        }
        "tools/list" => Json(reply(json!({ "tools": [{ "name": "echo" }] }))).into_response(),
        "tools/call" => {
            fake.called.fetch_add(1, SeqCst);
            let failed = body["params"]["arguments"]["fail"] == true;
            let result = json!({
                "content": [{ "type": "text", "text": "{\"said\":\"ahoj\"}" }],
                "structuredContent": { "said": "ahoj" }, "isError": failed
            });
            // The stream stays open after the answer. Clients must not wait for its end.
            let event = format!(
                ": hi\n\ndata: {{\"method\":\"notifications/progress\"}}\n\ndata: {}\n\n",
                reply(result)
            );
            let stream = async_stream::stream! {
                yield Ok::<_, std::convert::Infallible>(event);
                std::future::pending::<()>().await;
            };
            let body = axum::body::Body::from_stream(stream);
            ([(header::CONTENT_TYPE, "text/event-stream")], body).into_response()
        }
        _ => StatusCode::ACCEPTED.into_response(),
    }
}

#[tokio::test]
async fn tool_calls_reuse_the_session_and_recover_when_it_is_gone() {
    let (base, fake) = fake_server().await;
    let url = format!("{base}/mcp");
    let client = Client::new();
    let server = McpServer { client: &client, url: &url, token: Some("good"), auth_header: None };

    let (name, tools) = server.discover_tools().await.unwrap();
    assert_eq!((name.as_deref(), tools.len()), (Some("Fake"), 1));
    let before = fake.initialized.load(SeqCst);
    for _ in 0..3 {
        let result = server.call_tool("echo", json!({})).await.unwrap();
        assert_eq!(result, json!({ "said": "ahoj" }));
    }
    assert_eq!(fake.initialized.load(SeqCst) - before, 1);

    fake.session.store(7, SeqCst);
    server.call_tool("echo", json!({})).await.unwrap();
    assert_eq!(fake.initialized.load(SeqCst) - before, 2);
    assert_eq!(fake.called.load(SeqCst), 4);

    let error = server.call_tool("echo", json!({ "fail": true })).await.unwrap_err();
    assert!(error.to_string().contains("ahoj"));
}

#[test]
fn replies_are_found_in_plain_json_and_event_streams() {
    assert_eq!(parse_json_or_sse_json("{\"a\":1}").unwrap()["a"], 1);
    let events = "event: message\ndata: {\"a\":1}\n\ndata: [DONE]\n";
    assert_eq!(parse_json_or_sse_json(events).unwrap()["a"], 1);
    assert!(parse_json_or_sse_json("<html>").is_err());
}
