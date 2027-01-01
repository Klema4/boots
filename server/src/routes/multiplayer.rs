use crate::{auth::issue_device_token, ids::*, state::AppState};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use serde_json::{Value, json};
use tower::ServiceExt;
pub(super) async fn call(
    app: &Router,
    method: &str,
    url: &str,
    token: &str,
    body: Value,
    status: u16,
) -> Value {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(format!("/v1/{url}"))
                .header("Authorization", format!("Bearer {token}"))
                .header("Content-Type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), status, "{method} {url}");
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}
#[tokio::test]
async fn shared_chats_follow_membership_and_keep_account_data_private() -> anyhow::Result<()> {
    let pool = sqlx::SqlitePool::connect("sqlite::memory:").await?;
    crate::db::run_migrations(&pool).await?;
    let mut config = crate::config::Config::from_env()?;
    config.openrouter_api_key = None;
    config.allow_registration = false;
    let mut s = AppState::new(
        pool.clone(),
        config,
        crate::models::ModelRegistry::load(None)?,
        Default::default(),
    );
    crate::routes::chat_tests::serve_chat(&mut s).await?;
    let owner = new_entity_id();
    sqlx::query("INSERT INTO principals(id,created_at,is_admin) VALUES(?,1,1)")
        .bind(owner.as_bytes().as_slice())
        .execute(&pool)
        .await?;
    let admin = issue_device_token(&s, &owner.to_string())?;
    let mut public = s.clone();
    let policy = std::sync::Arc::make_mut(&mut public.config);
    policy.allow_registration = true;
    policy.join_password = Some("test-registration-password".into());
    let open = super::api_v1().with_state(public);
    call(
        &open,
        "POST",
        "pairing/request",
        "",
        json!({"password":"wrong"}),
        403,
    )
    .await;
    let code = call(
        &open,
        "POST",
        "pairing/request",
        "",
        json!({"password":"test-registration-password"}),
        200,
    )
    .await;
    let registered = call(&open, "POST", "pairing/complete", "", code, 200).await;
    let third = registered["device_token"].as_str().unwrap();
    let app = super::api_v1().with_state(s);
    let device = call(
        &app,
        "POST",
        "invitations",
        &admin,
        json!({"device":true}),
        200,
    )
    .await;
    let paired = call(&app, "POST", "pairing/complete", "", device, 200).await;
    assert_eq!(paired["principal_id"], owner.to_string());
    call(&app, "POST", "pairing/request", "", json!({}), 403).await;
    let invite = call(
        &app,
        "POST",
        "invitations",
        &admin,
        json!({"device":false}),
        200,
    )
    .await;
    let user = call(&app, "POST", "pairing/complete", "", invite.clone(), 200).await;
    call(&app, "POST", "pairing/complete", "", invite, 401).await;
    let other = user["device_token"].as_str().unwrap();
    call(
        &app,
        "POST",
        "invitations",
        other,
        json!({"device":false}),
        403,
    )
    .await;
    call(
        &app,
        "PUT",
        "members",
        other,
        json!({"name":"Ada","avatar":"🐝"}),
        204,
    )
    .await;
    let bot = call(
        &app,
        "POST",
        "bots",
        &admin,
        json!({"name":"Team","instructions":"test"}),
        200,
    )
    .await;
    let id = bot["id"].as_str().unwrap();
    let access = format!("bots/{id}/access");
    call(&app, "GET", &format!("bots/{id}"), other, json!({}), 404).await;
    call(&app, "PUT", &access, other, json!({"global":true}), 403).await;
    for scope in [json!(id), Value::Null] {
        call(
            &app,
            "POST",
            "memories",
            &admin,
            json!({"bot_id":scope,"content":"an example"}),
            200,
        )
        .await;
    }
    let grant = |enabled: bool| json!({"member":user["principal_id"],"enabled":enabled});
    call(&app, "PUT", &access, &admin, grant(true), 204).await;
    call(&app, "GET", &format!("bots/{id}"), third, json!({}), 404).await;
    let members = call(&app, "GET", "members", &admin, json!({}), 200).await;
    assert!(
        members
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["shares"] == json!([id]))
    );
    let memories = call(
        &app,
        "GET",
        &format!("memories?bot_id={id}"),
        other,
        json!({}),
        200,
    )
    .await;
    assert_eq!(memories.as_array().unwrap().len(), 1);
    assert_eq!(memories[0]["bot_id"], id);
    let saved = call(
        &app,
        "POST",
        "memories",
        other,
        json!({"bot_id":id,"content":"shared fact"}),
        200,
    )
    .await;
    call(
        &app,
        "DELETE",
        &format!("memories/{}", saved["id"].as_str().unwrap()),
        other,
        json!({}),
        404,
    )
    .await;
    let path = format!("memories/{}", saved["id"].as_str().unwrap());
    let edit = json!({"original":"shared fact","content":"updated fact"});
    call(&app, "PATCH", &path, other, edit.clone(), 409).await;
    for invalid in [json!("   "), json!("ž".repeat(501))] {
        call(
            &app,
            "PATCH",
            &path,
            &admin,
            json!({"original":"shared fact","content":invalid}),
            400,
        )
        .await;
    }
    call(&app, "PATCH", &path, &admin, edit.clone(), 204).await;
    call(&app, "PATCH", &path, &admin, edit, 409).await;
    let visible = call(
        &app,
        "GET",
        &format!("memories?bot_id={id}"),
        &admin,
        json!({}),
        200,
    )
    .await;
    assert_eq!(visible.as_array().unwrap().len(), 2);
    assert!(
        visible
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["id"] == saved["id"] && m["content"] == "updated fact" && m["bot_id"] == id)
    );
    assert!(
        visible
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["content"] == "an example")
    );
    let session = call(
        &app,
        "POST",
        "sessions",
        other,
        json!({"bot_id":id,"message":"hello"}),
        200,
    )
    .await;
    let path = format!("sessions/{}", session["session_id"].as_str().unwrap());
    let chat = format!("{path}/messages");
    call(&app, "DELETE", &path, other, json!({}), 404).await;
    let msg = json!({"message":"hello","continuation_token":session["continuation_token"]});
    call(&app, "POST", &chat, &admin, msg.clone(), 200).await;
    call(&app, "POST", &chat, other, msg, 409).await;
    let rows = call(&app, "GET", &chat, other, json!({}), 200).await;
    assert_eq!(rows["messages"][0]["author_id"], user["principal_id"]);
    assert!(
        rows["messages"][0]["author"]
            .as_str()
            .unwrap()
            == "🐝 Ada"
    );
    assert_eq!(rows["messages"][1]["author_id"], owner.to_string());
    assert_eq!(rows["messages"][2]["role"], "assistant");
    call(&app, "PUT", &access, &admin, grant(false), 204).await;
    call(&app, "GET", &chat, other, json!({}), 404).await;
    call(&app, "PUT", &access, &admin, json!({"global":true}), 204).await;
    call(&app, "GET", &chat, other, json!({}), 200).await;
    call(&app, "GET", &chat, third, json!({}), 200).await;
    call(&app, "PUT", &access, &admin, json!({"global":false}), 204).await;
    call(&app, "GET", &chat, other, json!({}), 404).await;
    Ok(())
}

#[tokio::test]
async fn websocket_follows_access_and_reconnects_to_current_history() -> anyhow::Result<()> {
    use boots_client::{BootsClient, CreateBotRequest, LiveEvent};
    use futures::{Stream, StreamExt};
    use std::{pin::Pin, time::Duration};
    type Feed = Pin<Box<dyn Stream<Item = LiveEvent> + Send>>;
    async fn expect(feed: &mut Feed, event: LiveEvent) {
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(3), feed.next())
                .await
                .unwrap(),
            Some(event)
        );
    }
    let pool = sqlx::SqlitePool::connect("sqlite::memory:").await?;
    crate::db::run_migrations(&pool).await?;
    let mut config = crate::config::Config::from_env()?;
    config.openrouter_api_key = None;
    let mut state = AppState::new(
        pool.clone(),
        config,
        crate::models::ModelRegistry::load(None)?,
        Default::default(),
    );
    crate::routes::chat_tests::serve_chat(&mut state).await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let base = BootsClient::new(format!("http://{}", listener.local_addr()?));
    let api = super::api_v1().with_state(state.clone());
    let server = tokio::spawn(async move { axum::serve(listener, api).await.unwrap() });
    let admin = new_entity_id();
    let member = new_entity_id();
    for id in [admin, member] {
        sqlx::query("INSERT INTO principals(id,created_at,is_admin) VALUES(?,1,?)")
            .bind(id)
            .bind(id == admin)
            .execute(&pool)
            .await?;
    }
    let owner = base
        .clone()
        .with_token(issue_device_token(&state, &admin.to_string())?);
    let guest = base.with_token(issue_device_token(&state, &member.to_string())?);
    let bot = owner
        .create_bot(&CreateBotRequest {
            name: "Live".into(),
            ..Default::default()
        })
        .await?;
    let id = bot.id.as_str();
    let mut feed: Feed = Box::pin(guest.live().await?);
    expect(&mut feed, LiveEvent::Sync).await;
    let mut own: Feed = Box::pin(owner.live().await?);
    expect(&mut own, LiveEvent::Sync).await;
    let chat = owner.create_session(id).await?;
    let sid = &chat.session_id;
    let changed = |deleted| LiveEvent::Chat {
        bot_id: id.into(),
        session_id: sid.clone(),
        deleted,
    };
    expect(&mut own, changed(false)).await;
    let share = |enabled: bool| json!({"member":member.to_string(),"enabled":enabled});
    owner.update_members(Some(id), share(true)).await?;
    // The guest must not have received the earlier private chat event.
    expect(&mut feed, LiveEvent::Bots).await;
    assert!(!guest.get_bot(id).await?.owned);
    let mut reply = owner
        .post_message_stream(sid, &chat.continuation_token, "hello", vec![])
        .await?;
    expect(&mut feed, changed(false)).await;
    assert_eq!(guest.list_messages(sid, 100).await?.messages[0].content, "hello");
    while let Some(item) = reply.next().await {
        item?;
    }
    expect(&mut feed, changed(false)).await;
    assert_eq!(
        guest.list_messages(sid, 100).await?.messages[1].role,
        "assistant"
    );
    owner.toggle_reaction(sid, 2, "👍").await?;
    expect(&mut feed, changed(false)).await;
    owner.update_members(Some(id), share(false)).await?;
    expect(&mut feed, LiveEvent::Bots).await;
    assert!(guest.list_messages(sid, 100).await.is_err());
    owner.toggle_reaction(sid, 2, "👍").await?;
    owner
        .update_members(Some(id), json!({"global":true}))
        .await?;
    // The reaction after revocation must not precede the global share.
    expect(&mut feed, LiveEvent::Bots).await;
    drop(feed);
    owner.toggle_reaction(sid, 2, "👍").await?;
    let mut feed: Feed = Box::pin(guest.live().await?);
    expect(&mut feed, LiveEvent::Sync).await;
    assert_eq!(
        guest.list_messages(sid, 100).await?.messages[1].reactions,
        vec!["👍"]
    );
    owner.delete_session(sid).await?;
    expect(&mut feed, changed(true)).await;
    server.abort();
    Ok(())
}

#[tokio::test]
async fn registration_switch_controls_new_accounts_only() -> anyhow::Result<()> {
    use boots_client::BootsClient;

    let pool = sqlx::SqlitePool::connect("sqlite::memory:").await?;
    crate::db::run_migrations(&pool).await?;
    let mut config = crate::config::Config::from_env()?;
    config.allow_registration = false;
    config.join_password = None;
    let mut state = AppState::new(
        pool.clone(),
        config,
        crate::models::ModelRegistry::load(None)?,
        Default::default(),
    );
    let id = new_entity_id();
    sqlx::query("INSERT INTO principals(id,created_at,is_admin) VALUES(?,1,1)")
        .bind(id)
        .execute(&pool)
        .await?;
    let token = issue_device_token(&state, &id.to_string())?;
    let app = super::api_v1().with_state(state.clone());
    *state.server_update.write().await = Some("1.2.3".into());
    let path = "settings/registration";
    call(&app, "PUT", path, "", json!({"public":true}), 401).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let base = BootsClient::new(format!("http://{}", listener.local_addr()?));
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let admin = base.clone().with_token(token.clone());
    let settings = || async {
        admin
            .members()
            .await
            .unwrap()
            .into_iter()
            .find(|m| m.me)
            .unwrap()
            .registration
            .unwrap()
    };
    assert!(!settings().await.public);
    assert!(
        base.register("")
            .await
            .unwrap_err()
            .to_string()
            .contains("invitation")
    );
    admin.set_registration(true).await?;
    assert!(settings().await.public);
    assert!(!settings().await.password_required);
    let account = base
        .pairing_complete(&base.register("").await?.code)
        .await?;
    assert_ne!(account.principal_id, id.to_string());
    let member = base.clone().with_token(account.device_token);
    let members = member.members().await?;
    assert!(members.iter().all(|m| m.server_update.is_none()));
    assert!(members.iter().all(|m| m.registration.is_none()));
    assert!(members.iter().any(|m| m.me && !m.admin));
    assert!(member.set_registration(false).await.is_err());
    let pending = base.register("").await?.code;
    let invitation = admin.invite(false).await?;
    let device = member.invite(true).await?;

    // A new server instance using the same DB still respects the admin's choice
    // and continues to enforce the configured join password.
    let config = std::sync::Arc::make_mut(&mut state.config);
    config.join_password = Some("test-registration-password".into());
    let protected = super::api_v1().with_state(state.clone());
    let rows = call(&protected, "GET", "members", &token, json!({}), 200).await;
    let me = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["me"] == true)
        .unwrap();
    assert_eq!(me["server_update"], "1.2.3");
    assert_eq!(
        me["registration"],
        json!({"public":true,"password_required":true})
    );
    call(&protected, "POST", "pairing/request", "", json!({}), 403).await;
    let password = json!({"password":"test-registration-password"});
    call(
        &protected,
        "POST",
        "pairing/request",
        "",
        password.clone(),
        200,
    )
    .await;

    admin.set_registration(false).await?;
    assert!(!settings().await.public);
    assert!(base.register("").await.is_err());
    assert!(base.pairing_complete(&pending).await.is_err());
    assert_eq!(
        base.pairing_complete(&device).await?.principal_id,
        account.principal_id
    );
    assert_ne!(
        base.pairing_complete(&invitation).await?.principal_id,
        id.to_string()
    );
    let bots = member.list_bots().await?;
    assert_eq!(bots.len(), 1);
    assert!(bots[0].owned && !bots[0].shared && !bots[0].is_global);
    std::sync::Arc::make_mut(&mut state.config).allow_registration = true;
    let restarted = super::api_v1().with_state(state);
    call(&restarted, "POST", "pairing/request", "", password, 403).await;
    server.abort();
    Ok(())
}
