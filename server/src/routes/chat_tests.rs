use super::multiplayer::call;
use crate::{auth::issue_device_token, ids::new_entity_id, state::AppState};
use axum::{Router, body::Body, http::Request};
use futures::StreamExt;
use serde_json::{Value, json};
use std::time::Duration;
use tower::ServiceExt;

struct Chat {
    app: Router,
    token: String,
    bot: String,
    session: String,
}

impl Chat {
    async fn new() -> anyhow::Result<Self> {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        crate::db::run_migrations(&pool).await?;
        let mut config = crate::config::Config::from_env()?;
        config.openrouter_api_key = None;
        config.data_dir = std::env::temp_dir().join("boots-chat-tests");
        let models = crate::models::ModelRegistry::load(None)?;
        let mut state = AppState::new(pool.clone(), config, models, Default::default());
        serve_chat(&mut state).await?;
        let owner = new_entity_id();
        sqlx::query("INSERT INTO principals(id,created_at) VALUES(?,1)")
            .bind(owner.as_bytes().as_slice())
            .execute(&pool)
            .await?;
        let token = issue_device_token(&state, &owner.to_string())?;
        let app = super::api_v1().with_state(state);
        let bot = call(&app, "POST", "bots", &token, json!({"name":"Test"}), 200).await;
        let bot = bot["id"].as_str().unwrap().to_owned();
        let body = json!({ "bot_id": bot });
        let session = call(&app, "POST", "sessions", &token, body, 200).await;
        let session = session["session_id"].as_str().unwrap().to_owned();
        Ok(Self { app, token, bot, session })
    }

    async fn get(&self, query: &str) -> Value {
        let path = format!("sessions/{}/messages{query}", self.session);
        call(&self.app, "GET", &path, &self.token, Value::Null, 200).await
    }

    /// Returns the response while the reply is still being written.
    async fn send(&self, message: &str) -> axum::response::Response {
        let token = self.get("").await["continuation_token"].clone();
        let request = Request::builder()
            .method("POST")
            .uri(format!("/v1/sessions/{}/messages", self.session))
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Content-Type", "application/json")
            .body(Body::from(
                json!({"continuation_token": token, "message": message}).to_string(),
            ))
            .unwrap();
        self.app.clone().oneshot(request).await.unwrap()
    }

    async fn finished(&self) -> Value {
        for _ in 0..200 {
            let chat = self.get("").await;
            if chat["replying"] == false {
                return chat;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the reply did not finish");
    }
}

#[tokio::test]
async fn messages_are_paged_from_the_newest() -> anyhow::Result<()> {
    let chat = Chat::new().await?;
    for text in ["one", "two"] {
        drop(chat.send(text).await);
        chat.finished().await;
    }
    let seqs = |v: &Value| -> Vec<i64> {
        let rows = v["messages"].as_array().unwrap().iter();
        rows.map(|m| m["seq"].as_i64().unwrap()).collect()
    };
    let all = chat.get("").await;
    assert_eq!((seqs(&all), &all["has_more"]), (vec![1, 2, 3, 4], &json!(false)));
    let last = chat.get("?limit=3").await;
    assert_eq!((seqs(&last), &last["has_more"]), (vec![2, 3, 4], &json!(true)));
    let older = chat.get("?limit=3&before=2").await;
    assert_eq!((seqs(&older), &older["has_more"]), (vec![1], &json!(false)));
    Ok(())
}

#[tokio::test]
async fn a_reply_survives_a_lost_connection_and_can_be_stopped() -> anyhow::Result<()> {
    let chat = Chat::new().await?;
    drop(chat.send("alpha beta gamma omega").await);
    let saved = chat.finished().await;
    let reply = saved["messages"][1]["content"].as_str().unwrap();
    assert!(reply.contains("omega"), "{reply}");

    let words = vec!["word"; 150].join(" ");
    let mut body = chat.send(&words).await.into_body().into_data_stream();
    for _ in 0..5 {
        body.next().await.unwrap()?;
    }
    let path = format!("sessions/{}/stop", chat.session);
    call(&chat.app, "POST", &path, &chat.token, Value::Null, 204).await;
    let stopped = chat.finished().await;
    let reply = stopped["messages"][3]["content"].as_str().unwrap();
    assert!(!reply.is_empty() && reply.len() < words.len() / 2, "{reply}");
    call(&chat.app, "POST", &path, &chat.token, Value::Null, 409).await;
    // The next message needs the token written after stopping.
    drop(chat.send("hello again friend").await);
    assert_eq!(chat.finished().await["messages"].as_array().unwrap().len(), 6);
    Ok(())
}

#[tokio::test]
async fn bot_changes_touch_only_the_sent_fields() -> anyhow::Result<()> {
    let chat = Chat::new().await?;
    let path = format!("bots/{}", chat.bot);
    let patch = async |body: Value, status| {
        call(&chat.app, "PATCH", &path, &chat.token, body, status).await
    };
    let first = patch(
        json!({"name":" Petra ","chat_model":"a/b","avatar_shape":"cloud","accent_color":"#ABCDEF"}),
        200,
    )
    .await;
    assert_eq!(
        json!([first["name"], first["chat_model"], first["avatar_shape"], first["accent_color"]]),
        json!(["Petra", "a/b", "cloud", "#abcdef"])
    );
    let second = patch(json!({"chat_model":""}), 200).await;
    assert_eq!(second["chat_model"], Value::Null);
    assert_eq!(second["avatar_shape"], "cloud");
    assert_eq!(second["instructions"], first["instructions"]);
    patch(json!({"name":" "}), 400).await;
    patch(json!({"name":"Kept?","accent_color":"red"}), 400).await;
    let path = format!("bots/{}", new_entity_id());
    call(&chat.app, "PATCH", &path, &chat.token, json!({"name":"x"}), 404).await;
    let unchanged = patch(json!({}), 200).await;
    assert_eq!(unchanged["name"], "Petra");
    Ok(())
}

/// Only tests that need a stream get an explicit local provider.
pub(crate) async fn serve_chat(state: &mut AppState) -> anyhow::Result<()> {
    use axum::{Json, routing::post};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    state.test_chat_endpoint = Some(format!("http://{}/", listener.local_addr()?));
    std::sync::Arc::make_mut(&mut state.config).openrouter_api_key = Some("fixture".into());
    let app = Router::new().route("/", post(|Json(body): Json<Value>| async move {
        let messages = body["messages"].as_array().unwrap();
        let text = messages.last().unwrap()["content"].as_str().unwrap_or("image").to_owned();
        Body::from_stream(async_stream::stream! {
            for word in text.split_inclusive(' ') {
                let delta = json!({"choices":[{"delta":{"content":word}}]});
                yield Ok::<_, std::convert::Infallible>(format!("data: {delta}\n\n"));
                tokio::time::sleep(Duration::from_millis(15)).await;
            }
            yield Ok("data: [DONE]\n\n".to_owned());
        })
    }));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Ok(())
}

#[tokio::test]
async fn long_reply_streams_as_separate_saved_messages() -> anyhow::Result<()> {
    let chat = Chat::new().await?;
    let first = "ě".repeat(330);
    let text = format!("{first}\n\nDruhá zpráva.");
    let response = chat.send(&text).await;
    let bytes = axum::body::to_bytes(response.into_body(), 8192).await?;
    let events: Vec<_> = std::str::from_utf8(&bytes)?.lines().filter_map(boots_stream::parse_ndjson_line).collect();
    assert_eq!(events.iter().filter(|e| e.event_type == "message.break").count(), 1);
    let saved = chat.finished().await;
    assert_eq!(saved["messages"][1]["content"], first);
    assert_eq!(saved["messages"][2]["content"], "Druhá zpráva.");
    assert_eq!(saved["messages"][2]["seq"], 3);
    drop(chat.send("Další").await);
    assert_eq!(chat.finished().await["messages"][4]["seq"], 5);
    Ok(())
}
