//! The whole path against a fake Discord: settings, the connection, chatting and commands.

use super::*;
use crate::{
    ids::{new_entity_id, now_unix},
    models::ModelRegistry,
};
use axum::{
    body::Bytes,
    extract::{
        WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{Method, Uri},
    response::Response,
    routing::any,
};
use tokio::sync::{broadcast, mpsc};

const APP: &str = "100";
const BOT_USER: &str = "101";
const USER: &str = "200";
const DM: &str = "300";
const CHANNEL: &str = "400";

struct Fake {
    calls: Mutex<Vec<(Method, String, Value)>>,
    greetings: mpsc::UnboundedSender<Value>,
    /// Events for the bot. `null` drops the connection.
    events: broadcast::Sender<Value>,
}

impl Fake {
    fn take(&self, method: Method, path: &str) -> Vec<Value> {
        let mut calls = self.calls.lock().unwrap();
        let (found, rest) = calls.drain(..).partition(|c| c.0 == method && c.1.contains(path));
        *calls = rest;
        found.into_iter().map(|c| c.2).collect()
    }

    async fn wait(&self, method: Method, path: &str) -> Value {
        for _ in 0..300 {
            if let Some(body) = self.take(method.clone(), path).into_iter().next() {
                return body;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("no {method} {path}, only {:?}", self.calls.lock().unwrap());
    }
}

async fn rest(State(fake): State<Arc<Fake>>, method: Method, uri: Uri, body: Bytes) -> Json<Value> {
    let body = serde_json::from_slice(&body).unwrap_or_default();
    let path = uri.path().to_owned();
    let user = |id: &str| json!({"id": id, "username": "adam"});
    let count = {
        let mut calls = fake.calls.lock().unwrap();
        calls.push((method.clone(), path.clone(), body));
        calls.len()
    };
    let reads_all = 1 << 19;
    Json(match (method.as_str(), path.as_str()) {
        ("GET", "/gateway/bot") => json!({"url": BASE_WS.get()}),
        ("GET", "/applications/@me") => json!({"id": APP, "owner": user(USER), "flags": 1 << 15,
            "integration_types_config": {"0": {"oauth2_install_params": {"scopes": ["bot"], "permissions": "8"}}}}),
        ("PATCH", "/applications/@me") => json!({"flags": reads_all}),
        ("GET", "/applications/100/commands") => json!([{"id": "1", "name": "play"}, {"id": "2", "name": "ask", "type": 1}]),
        ("GET", "/channels/400") => json!({"name": "obecné"}),
        ("GET", _) if path.starts_with("/users/") => user(USER),
        ("POST", "/users/@me/channels") => json!({"id": DM}),
        _ => json!({"id": (1000 + count).to_string()}),
    })
}

static BASE_WS: std::sync::OnceLock<String> = std::sync::OnceLock::new();

async fn socket(State(fake): State<Arc<Fake>>, ws: WebSocketUpgrade) -> Response {
    ws.on_upgrade(async move |mut ws: WebSocket| {
        let text = |value: Value| Message::Text(value.to_string().into());
        let hello = json!({"op": 10, "d": {"heartbeat_interval": 45000}, "s": null, "t": null});
        ws.send(text(hello)).await.unwrap();
        let mut events = fake.events.subscribe();
        let mut seq = 1;
        loop {
            tokio::select! {
                Some(Ok(message)) = ws.recv() => {
                    let Ok(message) = serde_json::from_str::<Value>(message.to_text().unwrap()) else { return };
                    match message["op"].as_u64() {
                        Some(2) => ws.send(text(json!({"op": 0, "s": 1, "t": "READY", "d": {
                            "session_id": "abc", "resume_gateway_url": BASE_WS.get(), "user": {"id": BOT_USER}, "application": {"id": APP}}}))).await.unwrap(),
                        Some(6) => ws.send(text(json!({"op": 0, "s": seq, "t": "RESUMED", "d": null}))).await.unwrap(),
                        _ => { ws.send(text(json!({"op": 11}))).await.unwrap(); continue }
                    }
                    fake.greetings.send(message).unwrap();
                }
                Ok(mut event) = events.recv() => {
                    if event.is_null() { return }
                    seq += 1;
                    event["op"] = json!(0);
                    event["s"] = json!(seq);
                    if ws.send(text(event)).await.is_err() { return }
                }
                else => return,
            }
        }
    })
}

fn message(author: &str, guild: bool, content: &str, more: Value) -> Value {
    let mut d = json!({"id": "900", "type": 0, "channel_id": if guild { CHANNEL } else { DM }, "content": content,
        "author": {"id": author, "username": "someone"}, "mentions": [], "attachments": []});
    if guild {
        d["guild_id"] = json!("500");
    }
    for (key, value) in more.as_object().into_iter().flatten() {
        d[key] = value.clone();
    }
    json!({"t": "MESSAGE_CREATE", "d": d})
}

fn command(user: &str, name: &str, options: Value) -> Value {
    json!({"t": "INTERACTION_CREATE", "d": {"id": "800", "token": "tok", "type": 2, "channel_id": CHANNEL, "context": 0,
        "member": {"user": {"id": user, "username": "adam"}}, "data": {"type": 1, "name": name, "options": options}}})
}

#[tokio::test]
async fn chats_with_the_owner_and_nobody_else() -> Result<()> {
    let (greetings, mut greeted) = mpsc::unbounded_channel();
    let fake = Arc::new(Fake { calls: Mutex::default(), greetings, events: broadcast::channel(32).0 });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    api::BASE.set(format!("http://{address}")).expect("no other test talks to Discord");
    BASE_WS.set(format!("ws://{address}/gateway")).unwrap();
    let app = Router::new()
        .route("/gateway/", any(socket))
        .fallback(rest)
        .with_state(fake.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await?;
    crate::db::run_migrations(&pool).await?;
    let config = crate::config::Config {
        listen: "127.0.0.1:0".into(),
        data_dir: "./data".into(),
        jwt_secret: "test-jwt-secret".into(),
        connector_secret: None,
        google_oauth_client_id: None,
        google_oauth_client_secret: None,
        openrouter_api_key: None,
        default_chat_model: "openai/gpt-4o-mini".into(),
        allow_registration: true,
        join_password: None,
        public_url: None,
        setup_complete: false,
    };
    let mut state = AppState::new(pool.clone(), config, ModelRegistry::load(None)?, Default::default());
    crate::routes::chat_tests::serve_chat(&mut state).await?;
    let (owner, first): (Uuid, Uuid) =
        sqlx::query_as("SELECT owner_principal_id,id FROM bots WHERE slug='default'").fetch_one(&pool).await?;
    let auth = || AuthPrincipal { principal_id: owner.to_string() };
    let save_all = |enabled, bot_id| Save { enabled, bot_id, routines: None, timezone: Some("Europe/Prague".into()) };

    // Nothing to set until the connector exists.
    assert!(show(State(state.clone()), auth()).await.unwrap().0.is_none());
    assert!(save(State(state.clone()), auth(), Json(save_all(Some(true), None))).await.is_err());
    let connector = new_entity_id();
    let secrets = ConnectorSecrets { access_token: Some("Bot secret".into()), ..Default::default() };
    sqlx::query("INSERT INTO connectors(id,owner_principal_id,provider,label,status,auth_kind,credentials_enc,created_at,updated_at)
                 VALUES(?,?,'discord','Discord','connected','token',?,1,1)")
        .bind(connector).bind(owner).bind(crate::connectors::encrypt_json(&state.config, &secrets)?)
        .execute(&pool).await?;

    start(state.clone());
    let saved = save(State(state.clone()), auth(), Json(save_all(Some(true), Some(first)))).await;
    assert!(saved.is_ok_and(|view| view.0.online));
    let installs = fake.wait(Method::PATCH, "/applications/@me").await;
    let params = &installs["integration_types_config"]["0"]["oauth2_install_params"];
    assert_eq!(params["scopes"], json!(["applications.commands", "bot"]));
    assert_eq!(params["permissions"], (PERMISSIONS | 8).to_string());
    // Commands of the application that Boots does not know stay.
    let commands = fake.wait(Method::PUT, "/commands").await;
    let names: Vec<_> = commands.as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["play", "ask", "bot", "new", "stop", "listen", SEND_COMMAND]);
    let hello = greeted.recv().await.unwrap();
    assert_eq!((&hello["op"], &hello["d"]["intents"]), (&json!(2), &json!(4608)));
    assert_eq!(hello["d"]["token"], "secret");

    // Private messages.
    let send = |event: Value| fake.events.send(event).unwrap();
    let to_dm = format!("/channels/{DM}/messages");
    let to_channel = format!("/channels/{CHANNEL}/messages");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(show(State(state.clone()), auth()).await.unwrap().0.unwrap().online);
    send(message(USER, false, "Ahoj, co umíš?", json!({})));
    let reply = fake.wait(Method::POST, &to_dm).await;
    assert!(reply["content"].as_str().unwrap().contains("Ahoj, co umíš?"), "{reply}");
    assert_eq!(reply["allowed_mentions"], json!({"parse": []}));
    let (chat, title, count): (Uuid, String, i64) =
        sqlx::query_as("SELECT id,title,message_count FROM sessions WHERE bot_id=?").bind(first).fetch_one(&pool).await?;
    assert_eq!((title.as_str(), count), ("Discord", 2));

    // A stranger gets one refusal and no bot ever sees their text.
    for _ in 0..2 {
        send(message("666", false, "tajné?", json!({"channel_id": "301"})));
    }
    assert_eq!(fake.wait(Method::POST, "/channels/301/").await["content"], "These bots are private. Only their owner can talk to them.");
    send(command("666", "ask", json!([{"name": "message", "value": "tajné?"}])));
    assert_eq!(fake.wait(Method::POST, "/callback").await["data"]["flags"], 64);

    // In a server the bot answers only when it is mentioned.
    send(message(USER, true, "jen tak", json!({})));
    let mention = json!([{"id": BOT_USER, "username": "boots"}]);
    send(message(USER, true, "<@101> co tohle?", json!({"mentions": mention, "id": "901", "type": 19,
        "referenced_message": {"id": "7", "channel_id": CHANNEL, "content": "první\ndruhý", "author": {"id": "9", "username": "Eva"}}})));
    let reply = fake.wait(Method::POST, &to_channel).await;
    assert_eq!(reply["message_reference"]["message_id"], "901");
    let asked = |session: Uuid| {
        sqlx::query_scalar::<_, String>("SELECT content FROM messages WHERE session_id=? AND role='user' ORDER BY seq DESC LIMIT 1")
            .bind(session).fetch_one(&pool)
    };
    let in_channel: Uuid = sqlx::query_scalar("SELECT id FROM sessions WHERE title='Discord · #obecné'").fetch_one(&pool).await?;
    assert_eq!(asked(in_channel).await?, "> Eva: první\n> druhý\n\nco tohle?");

    // Another bot can answer there. With more bots, each reply is signed.
    let petra = new_entity_id();
    sqlx::query("INSERT INTO bots(id,owner_principal_id,name,instructions,created_at) VALUES(?,?,'Petra','x',?)")
        .bind(petra).bind(owner).bind(now_unix()).execute(&pool).await?;
    send(command(USER, "bot", json!([{"name": "bot", "value": "petra"}])));
    assert_eq!(fake.wait(Method::POST, "/callback").await["data"]["content"], "**Petra** answers here now.");
    send(command(USER, "ask", json!([{"name": "message", "value": "Kolik je hodin?"}])));
    assert_eq!(fake.wait(Method::POST, "/callback").await, json!({"type": 5, "data": {"flags": 0}}));
    let reply = fake.wait(Method::PATCH, "/webhooks/100/tok/messages/@original").await;
    assert!(reply["content"].as_str().unwrap().starts_with("-# Petra\n"), "{reply}");

    // Messages from bots go to private messages, and a reply there continues their chat.
    let mut tools = crate::connectors::tools::build_tool_set(&[]);
    tools.chat = Some(crate::connectors::tools::ChatScope {
        owner: owner.as_bytes().to_vec(), bot: petra.as_bytes().to_vec(), private_session: Some(in_channel),
    });
    assert!(invoke(&state, &tools, &json!({"message": "x"})).await.is_err());
    attach(&pool, &mut tools).await?;
    invoke(&state, &tools, &json!({"message": "Hotovo!"})).await?;
    assert_eq!(fake.wait(Method::POST, &to_dm).await["content"], "-# Petra\nHotovo!");
    let post: String = sqlx::query_scalar("SELECT message_id FROM discord_posts ORDER BY id DESC LIMIT 1").fetch_one(&pool).await?;
    send(message(USER, false, "Díky", json!({"type": 19, "referenced_message":
        {"id": post, "channel_id": DM, "content": "Hotovo!", "author": {"id": BOT_USER, "username": "boots"}}})));
    fake.wait(Method::POST, &to_dm).await;
    assert_eq!(asked(in_channel).await?, "> Hotovo!\n\nDíky");
    deliver(&state, owner, first, chat, "Ráno".into(), "Dnes prší.".into());
    assert_eq!(fake.wait(Method::POST, &to_dm).await["content"], "-# Boots · Ráno\nDnes prší.");

    // Answering a question with a button.
    sqlx::query("INSERT INTO messages(session_id,seq,role,content,created_at,question_json) VALUES(?,99,'assistant','Kdy?',1,?)")
        .bind(chat).bind(r#"{"question":"Kdy?","options":["Dnes","Zítra"],"multiple":false}"#).execute(&pool).await?;
    send(json!({"t": "INTERACTION_CREATE", "d": {"id": "801", "token": "tok2", "type": 3, "channel_id": DM, "context": 1,
        "user": {"id": USER, "username": "adam"}, "message": {"content": "Kdy?"},
        "data": {"component_type": 2, "custom_id": format!("answer:{chat}:99:1")}}}));
    let update = fake.wait(Method::POST, "/callback").await;
    assert_eq!((&update["type"], &update["data"]["components"]), (&json!(7), &json!([])));
    fake.wait(Method::PATCH, "/webhooks/100/tok2/messages/").await;
    assert_eq!(asked(chat).await?, "Zítra");

    // The command in the menu of a message.
    let mut event = command(USER, SEND_COMMAND, json!([]));
    event["d"]["data"]["type"] = json!(3);
    event["d"]["data"]["target_id"] = json!("7");
    event["d"]["data"]["resolved"] = json!({"messages": {"7": {"content": "Sraz v 8", "author": {"id": "9", "username": "Eva"}}}});
    send(event);
    let menu = fake.wait(Method::POST, "/callback").await;
    let menu = &menu["data"]["components"][0]["components"][0];
    assert_eq!(menu["options"].as_array().unwrap().len(), 2);
    send(json!({"t": "INTERACTION_CREATE", "d": {"id": "802", "token": "tok3", "type": 3, "channel_id": CHANNEL, "context": 0,
        "member": {"user": {"id": USER, "username": "adam"}},
        "data": {"component_type": 3, "custom_id": menu["custom_id"], "values": [petra]}}}));
    fake.wait(Method::PATCH, "/webhooks/100/tok3/messages/@original").await;
    let latest: String = sqlx::query_scalar("SELECT content FROM messages WHERE role='user' ORDER BY id DESC LIMIT 1").fetch_one(&pool).await?;
    assert_eq!(latest, "> Eva: Sraz v 8");

    // A dropped connection is resumed.
    send(Value::Null);
    let resumed = greeted.recv().await.unwrap();
    assert_eq!((&resumed["op"], &resumed["d"]["session_id"]), (&json!(6), &json!("abc")));

    // Listening to a whole channel needs a permission and a new connection.
    tokio::time::sleep(Duration::from_millis(50)).await;
    fake.take(Method::POST, "/callback");
    send(command(USER, "listen", json!([{"name": "on", "value": true}])));
    fake.wait(Method::POST, "/callback").await;
    assert_eq!(fake.wait(Method::PATCH, "/applications/@me").await["flags"], 1 << 15 | 1 << 19);
    assert_eq!(greeted.recv().await.unwrap()["d"]["intents"], 4608 | 1 << 15);
    tokio::time::sleep(Duration::from_millis(50)).await;
    fake.take(Method::POST, &to_channel);
    send(message(USER, true, "teď bez zmínky", json!({})));
    assert!(fake.wait(Method::POST, &to_channel).await["content"].as_str().unwrap().contains("teď bez zmínky"));

    // A new chat, and nothing after turning it off.
    let sessions = || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM sessions").fetch_one(&pool);
    let before = sessions().await?;
    send(command(USER, "new", json!([])));
    fake.wait(Method::POST, "/callback").await;
    send(message(USER, true, "znovu", json!({})));
    fake.wait(Method::POST, &to_channel).await;
    assert_eq!(sessions().await?, before + 1);
    assert!(save(State(state.clone()), auth(), Json(save_all(Some(false), None))).await.is_ok());
    assert_eq!(fake.wait(Method::PUT, "/commands").await, json!([{"id": "1", "name": "play"}]));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(state.discord.running.lock().unwrap().is_empty());
    assert!(invoke(&state, &tools, &json!({"message": "x"})).await.is_err());
    Ok(())
}
