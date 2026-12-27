use super::*;
use crate::{
    auth::issue_device_token,
    connectors::tools::{ChatScope, build_tool_set},
    ids::new_entity_id,
};
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use serde_json::{Value, json};
use tower::ServiceExt;

#[test]
fn envelope_survives_restart_and_rejects_damage_or_rebinding() {
    let path = std::env::temp_dir().join(Uuid::new_v4().to_string());
    assert!(Key::file(&path, false).is_err());
    let first = Key::file(&path, true).unwrap();
    let mut blob = first.seal(b"one", b"secret").unwrap();
    assert_ne!(blob, first.seal(b"one", b"secret").unwrap());
    drop(first);
    let restored = Key::file(&path, false).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(&**restored.open(b"one", &blob).unwrap(), b"secret");
    assert!(restored.open(b"two", &blob).is_err());
    assert!(restored.open(b"one", &blob[..50]).is_err());
    for idx in [0, blob.len() - 1] {
        blob[idx] ^= 1;
        assert!(restored.open(b"one", &blob).is_err());
        blob[idx] ^= 1;
    }
}

struct Fixture {
    state: AppState,
    owner: Uuid,
    bot: Uuid,
    session: Uuid,
}
impl Fixture {
    async fn new() -> anyhow::Result<Self> {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await?;
        crate::db::run_migrations(&pool).await?;
        let (owner, bot) = sqlx::query_as::<_, (Uuid, Uuid)>("SELECT owner,bot FROM bot_scope")
            .fetch_one(&pool)
            .await?;
        let session = new_entity_id();
        sqlx::query("INSERT INTO sessions(id, principal_id, bot_id, continuation_token, created_at) VALUES(?, ?, ?, randomblob(16), 1)")
            .bind(session).bind(owner).bind(bot).execute(&pool).await?;
        let state = AppState::new(
            pool,
            crate::config::Config::from_env()?,
            crate::models::ModelRegistry::load(None)?,
            Default::default(),
        );
        let path = std::env::temp_dir().join(Uuid::new_v4().to_string());
        assert!(state.vault_key.set(Key::file(&path, true)?).is_ok());
        std::fs::remove_file(path)?;
        Ok(Self {
            state,
            owner,
            bot,
            session,
        })
    }
    async fn call(
        &self,
        principal: Uuid,
        method: &str,
        suffix: &str,
        payload: Value,
        expected: u16,
    ) -> Value {
        let token = issue_device_token(&self.state, &principal.to_string()).unwrap();
        let req = Request::builder()
            .method(method)
            .uri(format!("/v1/bots/{}/vault{suffix}", self.bot))
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(payload.to_string()))
            .unwrap();
        let response = crate::routes::api_v1()
            .with_state(self.state.clone())
            .oneshot(req)
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), expected);
        if expected == 200 {
            assert_eq!(response.headers()["cache-control"], "no-store");
        }
        let bytes = to_bytes(response.into_body(), 100000).await.unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("example-value"));
        serde_json::from_slice(&bytes).unwrap()
    }
}

#[tokio::test]
async fn vault_crud_scope_redaction_and_revocation() -> anyhow::Result<()> {
    let f = Fixture::new().await?;
    let owner = f.owner;
    let other = new_entity_id();
    let mut data = json!({"revision":0,"item":{"name":"TEST_KEY","label":"Example label","auth":"bearer",
       "endpoint":"https://example.org/user","hint":"for tests"},"value":"example-value"});
    f.call(other, "POST", "", data.clone(), 404).await;
    assert_eq!(
        f.call(owner, "POST", "", data.clone(), 200).await["revision"],
        1
    );
    f.call(owner, "POST", "", data.clone(), 409).await;
    let stored: Vec<u8> = sqlx::query_scalar("SELECT sealed FROM vaults")
        .fetch_one(&f.state.pool)
        .await?;
    for text in ["TEST_KEY", "example-value", "Example label", "example.org"] {
        assert!(!String::from_utf8_lossy(&stored).contains(text));
    }
    let mut ts = build_tool_set(&[]);
    ts.chat = Some(ChatScope {
        owner: owner.as_bytes().to_vec(),
        bot: f.bot.as_bytes().to_vec(),
        private_session: Some(f.session),
    });
    attach(&f.state, &mut ts).await;
    assert!(ts.system_note.contains("TEST_KEY") && ts.system_note.contains("for tests"));
    assert!(!ts.system_note.contains("example-value") && !ts.system_note.contains("example.org"));
    assert!(
        ts.definitions
            .iter()
            .any(|d| d.function.name == boots_stream::vault::READ)
    );
    assert!(
        read(
            &f.state,
            &ts,
            r#"{"name":"TEST_KEY","url":"https://other.example"}"#
        )
        .await
        .is_err()
    );
    data["revision"] = json!(1);
    f.call(owner, "POST", "", data.clone(), 400).await;
    data["original"] = json!("TEST_KEY");
    data["value"] = json!("");
    data["item"]["endpoint"] = json!("https://other.example/");
    f.call(owner, "POST", "", data.clone(), 400).await;
    data["item"]["endpoint"] = json!("");
    data["item"]["name"] = json!("RENAMED");
    f.call(owner, "POST", "", data, 200).await;
    let vault = Vault::load(&f.state, owner, f.bot).await.ok().unwrap();
    let record = &vault.records[0];
    let blob = STANDARD.decode(&record.ciphertext)?;
    assert_eq!(
        &**Key::load(&f.state)
            .await?
            .open(vault.aad(record.id).as_bytes(), &blob)?,
        b"example-value"
    );
    assert!(read(&f.state, &ts, r#"{"name":"RENAMED"}"#).await.is_err());
    f.call(other, "GET", "", Value::Null, 404).await;
    sqlx::query("UPDATE bots SET is_global=1")
        .execute(&f.state.pool)
        .await?;
    f.call(owner, "GET", "", Value::Null, 404).await;
    assert!(tools::current(&f.state, &ts).await.is_none());
    sqlx::query("UPDATE bots SET is_global=0")
        .execute(&f.state.pool)
        .await?;
    assert_eq!(
        f.call(owner, "GET", "", Value::Null, 200).await["items"][0]["name"],
        "RENAMED"
    );
    f.call(owner, "DELETE", "/RENAMED?revision=1", Value::Null, 409)
        .await;
    assert_eq!(
        f.call(owner, "DELETE", "/RENAMED?revision=2", Value::Null, 200)
            .await["items"],
        json!([])
    );
    Ok(())
}

#[tokio::test]
async fn secure_form_streams_and_reloads_but_never_carries_the_secret() -> anyhow::Result<()> {
    use boots_client::{BootsClient, StreamItem};
    use futures::TryStreamExt;
    let f = Fixture::new().await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let api = BootsClient::new(format!("http://{}", listener.local_addr()?))
        .with_token(issue_device_token(&f.state, &f.owner.to_string())?);
    let router = crate::routes::api_v1().with_state(f.state.clone());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let bot = f.bot.to_string();
    let chat = api.create_session(&bot).await?;
    let stream = api.post_desktop_message(&chat.session_id,&chat.continuation_token,"Request an API key for reports.",vec![], |prompt| async move {
        assert!(prompt.contains("request_api_key"));
        assert!(!prompt.contains("vault_read"));
        let marker = prompt.split_once(r#""boots_call":""#).unwrap().1.split('"').next().unwrap();
        Ok(json!({"boots_call":marker,"name":"request_api_key","arguments":{"title":"Reports"}}).to_string())
    }).await?;
    let events: Vec<_> = stream.try_collect().await?;
    assert!(events.iter().any(
        |e| matches!(e,StreamItem::ToolCompleted {connector, tool, ok:true, summary,..}
        if connector=="Vault" && tool=="request_api_key" && summary=="Reports")
    ));
    let saved = api.list_messages(&chat.session_id, 10).await?;
    let card = &saved.messages[1].tool_results[0];
    assert_eq!(card.summary, "Reports");
    let input: Save = serde_json::from_value(
        json!({"revision":0,"item":{"name":"REPORTS","auth":"api_key","endpoint":"https://example.org/reports"},"value":"example-value"}),
    )?;
    let list = api.save_vault(&bot, &input).await?;
    assert_eq!(list.items.len(), 1);
    let saved = api.list_messages(&chat.session_id, 10).await?;
    assert_eq!(saved.messages.len(), 2);
    let stream = api
        .post_desktop_message(
            &chat.session_id,
            &saved.continuation_token,
            "Continue the task",
            vec![],
            |prompt| async move {
                assert!(!prompt.contains("example-value"));
                assert!(!prompt.contains("example.org/reports"));
                assert!(prompt.contains("vault_read") && prompt.contains("REPORTS"));
                Ok("Available".into())
            },
        )
        .await?;
    let _: Vec<_> = stream.try_collect().await?;
    let list = api.remove_vault(&bot, "REPORTS", list.revision).await?;
    assert!(list.items.is_empty());
    server.abort();
    Ok(())
}

#[tokio::test]
async fn read_binds_the_saved_target_and_rechecks_access_before_sending() -> anyhow::Result<()> {
    let f = Fixture::new().await?;
    let data = json!({"revision":0,"item":{"name":"REPORTS","auth":"basic","username":"member",
        "endpoint":"https://reports.example.org/week?format=json"},"value":"example-value"});
    f.call(f.owner, "POST", "", data, 200).await;
    let mut ts = build_tool_set(&[]);
    ts.chat = Some(ChatScope {
        owner: f.owner.as_bytes().to_vec(),
        bot: f.bot.as_bytes().to_vec(),
        private_session: Some(f.session),
    });
    attach(&f.state, &mut ts).await;
    let args = r#"{"name":"REPORTS"}"#;
    let result = tools::read_with(&f.state, &ts, args, |req| async move {
        assert_eq!(req.method(), reqwest::Method::GET);
        assert_eq!(
            req.url().as_str(),
            "https://reports.example.org/week?format=json"
        );
        assert_eq!(
            req.headers()["authorization"],
            format!("Basic {}", STANDARD.encode("member:example-value"))
        );
        assert!(req.headers()["authorization"].is_sensitive());
        let reply = axum::http::Response::new(reqwest::Body::from(r#"{"sales":123}"#));
        Ok(reply.into())
    })
    .await
    .unwrap();
    assert_eq!(
        result,
        (
            "REPORTS".into(),
            json!({"untrusted_response":{"sales":123}})
        )
    );
    for (status, body) in [
        (200, r#"{"echo":"example-value"}"#),
        (302, "redirect"),
        (401, "example-value"),
    ] {
        let result = tools::read_with(&f.state, &ts, args, |_| async move {
            let reply = axum::http::Response::builder()
                .status(status)
                .body(reqwest::Body::from(body))
                .unwrap();
            Ok(reply.into())
        })
        .await;
        assert!(!result.unwrap_err().contains("example-value"));
    }
    sqlx::query("UPDATE bots SET is_global=1")
        .execute(&f.state.pool)
        .await?;
    assert!(
        tools::read_with(&f.state, &ts, args, |_| async {
            panic!("shared bot sent a request")
        })
        .await
        .is_err()
    );
    Ok(())
}

#[tokio::test]
async fn computer_grants_are_opt_in_and_bound_to_the_saved_revision() -> anyhow::Result<()> {
    let f = Fixture::new().await?;
    let item = json!({"name":"DATABASE_URL","auth":"basic","computer":true,"hint":"sales"});
    let url = "postgresql://analyst:example-value%40db@db.example.org:5432/reports?sslmode=require";
    let mut save = json!({"revision":0,"item":item,"value":url});
    for invalid in [
        "postgres://u:p@localhost/db",
        "postgres://u:p@192.168.1.1/db",
        "postgresql://u:p@db.example.org:22/reports",
        "postgresql://u:p@db.example.org/reports?hostaddr=127.0.0.1",
        "postgresql://u:p@db.example.org/reports?sslmode=disable",
        "postgres://u@db.example.org/db",
        "postgres://u:p@db.example.org/db#private",
        "https://db.example.org",
    ] {
        save["value"] = json!(invalid);
        f.call(f.owner, "POST", "", save.clone(), 400).await;
    }
    save["value"] = json!(url);
    save["item"]["name"] = json!("LD_PRELOAD");
    f.call(f.owner, "POST", "", save.clone(), 400).await;
    save["item"] = item.clone();
    save["item"]["computer"] = json!(false);
    f.call(f.owner, "POST", "", save.clone(), 200).await;
    save["original"] = json!("DATABASE_URL");
    save["revision"] = json!(1);
    save["item"] = item;
    save["value"] = json!("");
    f.call(f.owner, "POST", "", save.clone(), 400).await;
    save["value"] = json!(url);
    f.call(f.owner, "POST", "", save.clone(), 200).await;
    let mut conn = f.state.pool.acquire().await?;
    let grant = computer::delivery(&f.state, &mut conn, f.owner, f.bot, 2, "DATABASE_URL")
        .await
        .unwrap();
    assert!(grant.safe_output("42 rows"));
    for reflected in [url, "error example-value@db", "example-value%40db"] {
        assert!(!grant.safe_output(reflected));
    }
    for (owner, bot, revision, name) in [
        (f.owner, f.bot, 1, "DATABASE_URL"),
        (new_entity_id(), f.bot, 2, "DATABASE_URL"),
        (f.owner, new_entity_id(), 2, "DATABASE_URL"),
        (f.owner, f.bot, 2, "OTHER"),
    ] {
        assert!(
            computer::delivery(&f.state, &mut conn, owner, bot, revision, name)
                .await
                .is_none()
        );
    }
    drop(conn);
    save["revision"] = json!(2);
    save["value"] = json!("");
    save["item"]["name"] = json!("RENAMED");
    f.call(f.owner, "POST", "", save.clone(), 400).await;
    save["item"]["name"] = json!("DATABASE_URL");
    save["item"]["computer"] = json!(false);
    f.call(f.owner, "POST", "", save, 200).await;
    let mut conn = f.state.pool.acquire().await?;
    for rev in [2, 3] {
        assert!(
            computer::delivery(&f.state, &mut conn, f.owner, f.bot, rev, "DATABASE_URL")
                .await
                .is_none()
        );
    }
    Ok(())
}
