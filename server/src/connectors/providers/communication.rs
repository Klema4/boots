use anyhow::Context;
use crate::discord::api::{Api, Refused};
use reqwest::Client;
use serde_json::{Value, json};
use url::Url;

use crate::connectors::http::{
    base_url_or, error_text, int_arg, opt_token, require_base_url, require_secondary,
    require_token, require_username, send_empty, send_json, str_arg, str_arg_opt, validate_path_id,
};
use crate::connectors::providers::{ProviderToolSpec, VerificationOutcome, make_tool};
use crate::connectors::{ConnectorCatalogEntry, ConnectorConfig, ConnectorSecrets};

pub fn catalog() -> Vec<ConnectorCatalogEntry> {
    vec![
        ConnectorCatalogEntry {
            id: "slack".into(), name: "Slack".into(), category: "Communication".into(),
            description: "List channels, read recent conversation history, and post updates.".into(),
            accent_hex: "#e01e5a".into(), auth_methods: vec!["token".into(), "oauth".into()],
            supports_write: true, requires_token: true,
            token_label: "Bot or user token".into(), token_placeholder: "xoxb-… or xoxp-…".into(),
            setup_hint: "Create a Slack app with channels:read, channels:history (and chat:write for posting), install it, and paste the token.".into(),
            default_scopes: vec!["channels:read".into(), "channels:history".into(), "chat:write".into()],
            capabilities: vec!["List channels".into(), "Read channel history".into()],
            write_capabilities: vec!["Post messages".into()],
            tags: vec!["chat".into(), "team".into(), "messaging".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "discord".into(), name: "Discord".into(), category: "Communication".into(),
            description: "Chat with your bots on Discord through your own Discord app. Bots can also read channels and post to them.".into(),
            accent_hex: "#5865f2".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Bot Token".into(), token_placeholder: "Discord bot token".into(),
            setup_hint: "Open discord.com/developers/applications and create a new application. On its Bot page choose Reset Token and paste the token here. The Client Secret cannot receive messages.".into(),
            capabilities: vec!["Chat with your bots".into(), "List servers & channels".into(), "Read messages".into()],
            write_capabilities: vec!["Send messages".into()],
            tags: vec!["chat".into(), "bot".into(), "gaming".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "telegram".into(), name: "Telegram Bot".into(), category: "Communication".into(),
            description: "Read recent bot updates/messages and send messages to chats or channels via Bot API.".into(),
            accent_hex: "#26a5e4".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Bot Token".into(), token_placeholder: "123456:ABC-DEF…".into(),
            setup_hint: "Create a bot with @BotFather on Telegram and paste its HTTP API token.".into(),
            capabilities: vec!["Read recent updates".into(), "Get chat info".into()],
            write_capabilities: vec!["Send messages".into()],
            tags: vec!["chat".into(), "bot".into(), "messaging".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "mattermost".into(), name: "Mattermost".into(), category: "Communication".into(),
            description: "Connect your self-hosted Mattermost workspace to list teams, read channels, and post.".into(),
            accent_hex: "#0058cc".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Personal Access Token".into(), token_placeholder: "Mattermost PAT".into(),
            requires_base_url: true,
            base_url_label: Some("Mattermost Server URL".into()),
            base_url_placeholder: Some("https://chat.example.com".into()),
            setup_hint: "Enable Personal Access Tokens in Mattermost and enter your server URL and token.".into(),
            capabilities: vec!["List teams & channels".into(), "Read posts".into()],
            write_capabilities: vec!["Post messages".into()],
            tags: vec!["chat".into(), "self-hosted".into(), "slack-alt".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "zulip".into(), name: "Zulip".into(), category: "Communication".into(),
            description: "List Zulip streams, read messages, and post to topics on cloud or self-hosted servers.".into(),
            accent_hex: "#6492fe".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "API Key".into(), token_placeholder: "Zulip API key".into(),
            requires_base_url: true,
            base_url_label: Some("Zulip Server URL".into()),
            base_url_placeholder: Some("https://your-org.zulipchat.com".into()),
            requires_username: true,
            username_label: Some("Bot or User Email".into()),
            username_placeholder: Some("bot@your-org.zulipchat.com".into()),
            setup_hint: "Get your email and API key from Zulip → Personal Settings → Account & Privacy.".into(),
            capabilities: vec!["List streams".into(), "Get messages".into()],
            write_capabilities: vec!["Send stream messages".into()],
            tags: vec!["chat".into(), "self-hosted".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "ntfy".into(), name: "ntfy".into(), category: "Communication".into(),
            description: "Send push notifications to phones and desktops via public ntfy.sh or self-hosted ntfy.".into(),
            accent_hex: "#338574".into(), auth_methods: vec!["none".into(), "token".into()],
            supports_write: true, requires_token: false,
            token_label: "Access token (optional)".into(), token_placeholder: "tk_… (only if topic is protected)".into(),
            optional_base_url: true,
            base_url_label: Some("ntfy Server URL (optional, defaults to https://ntfy.sh)".into()),
            base_url_placeholder: Some("https://ntfy.sh".into()),
            default_base_url: Some("https://ntfy.sh".into()),
            setup_hint: "Works publicly with no auth on https://ntfy.sh (enable 'Allow write actions' to publish), or point to your self-hosted ntfy server.".into(),
            capabilities: vec!["Server health check".into()],
            write_capabilities: vec!["Publish push notifications".into()],
            tags: vec!["public".into(), "no-auth".into(), "notifications".into(), "self-hosted".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "pushover".into(), name: "Pushover".into(), category: "Communication".into(),
            description: "Send instant push alerts to your devices via Pushover.".into(),
            accent_hex: "#249df1".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Application API Token".into(), token_placeholder: "a…".into(),
            requires_secondary_secret: true,
            secondary_secret_label: Some("User / Group Key".into()),
            secondary_secret_placeholder: Some("u…".into()),
            setup_hint: "Create an app at pushover.net and paste both your Application API Token and User Key.".into(),
            capabilities: vec!["Verify credentials".into()],
            write_capabilities: vec!["Send push alerts".into()],
            tags: vec!["notifications".into(), "alerts".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "resend".into(), name: "Resend".into(), category: "Email".into(),
            description: "List verified domains and send transactional emails via Resend.".into(),
            accent_hex: "#e5e5e5".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Resend API Key".into(), token_placeholder: "re_…".into(),
            setup_hint: "Create an API key at resend.com/api-keys.".into(),
            capabilities: vec!["List domains".into(), "List recent emails".into()],
            write_capabilities: vec!["Send emails".into()],
            tags: vec!["email".into(), "smtp".into(), "transactional".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "sendgrid".into(), name: "SendGrid".into(), category: "Email".into(),
            description: "Check SendGrid email stats and send transactional emails.".into(),
            accent_hex: "#1a82e2".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "SendGrid API Key".into(), token_placeholder: "SG.…".into(),
            setup_hint: "Create an API key in SendGrid → Settings → API Keys.".into(),
            capabilities: vec!["Check account & verified senders".into()],
            write_capabilities: vec!["Send emails".into()],
            tags: vec!["email".into(), "transactional".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "mailgun".into(), name: "Mailgun".into(), category: "Email".into(),
            description: "Inspect Mailgun domains/events and send emails (US or EU region).".into(),
            accent_hex: "#f06b66".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Mailgun API Key".into(), token_placeholder: "key-… or private API key".into(),
            optional_base_url: true,
            base_url_label: Some("API Region URL (optional, EU: https://api.eu.mailgun.net)".into()),
            base_url_placeholder: Some("https://api.mailgun.net".into()),
            default_base_url: Some("https://api.mailgun.net".into()),
            requires_username: true,
            username_label: Some("Sending Domain".into()),
            username_placeholder: Some("mg.example.com".into()),
            setup_hint: "Enter your Mailgun domain and private API key. Switch URL to https://api.eu.mailgun.net for EU domains.".into(),
            capabilities: vec!["List recent events".into()],
            write_capabilities: vec!["Send emails".into()],
            tags: vec!["email".into(), "transactional".into()],
            ..Default::default()
        },
        ConnectorCatalogEntry {
            id: "zendesk".into(), name: "Zendesk".into(), category: "Communication".into(),
            description: "Search support tickets, read ticket details, create tickets, and post replies.".into(),
            accent_hex: "#03363d".into(), auth_methods: vec!["token".into()],
            supports_write: true, requires_token: true,
            token_label: "Zendesk API Token".into(), token_placeholder: "Zendesk API token".into(),
            requires_base_url: true,
            base_url_label: Some("Zendesk Subdomain URL".into()),
            base_url_placeholder: Some("https://your-company.zendesk.com".into()),
            requires_username: true,
            username_label: Some("Agent Email".into()),
            username_placeholder: Some("agent@company.com".into()),
            setup_hint: "Enable Token Access in Zendesk Admin Center → Apps and integrations → Zendesk API.".into(),
            capabilities: vec!["Search tickets".into(), "Get ticket".into()],
            write_capabilities: vec!["Create tickets".into(), "Add comment".into()],
            tags: vec!["support".into(), "tickets".into(), "helpdesk".into()],
            ..Default::default()
        },
    ]
}

pub fn tools(provider: &str) -> Option<Vec<ProviderToolSpec>> {
    Some(match provider {
        "slack" => vec![
            make_tool("slack_list_channels", "List public/private Slack channels visible to the connected token.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
            make_tool("slack_read_history", "Read recent messages from a Slack channel ID.", json!({ "type": "object", "required": ["channel_id"], "properties": { "channel_id": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("slack_post_message", "Post a message to a Slack channel ID.", json!({ "type": "object", "required": ["channel_id", "text"], "properties": { "channel_id": { "type": "string" }, "text": { "type": "string" } } }), true),
        ],
        "discord" => vec![
            make_tool("discord_list_guilds", "List Discord servers (guilds) the bot belongs to.", json!({ "type": "object", "properties": {} }), false),
            make_tool("discord_list_channels", "List channels in a Discord guild ID.", json!({ "type": "object", "required": ["guild_id"], "properties": { "guild_id": { "type": "string" } } }), false),
            make_tool("discord_read_messages", "Read recent messages from a Discord channel ID.", json!({ "type": "object", "required": ["channel_id"], "properties": { "channel_id": { "type": "string" }, "limit": { "type": "integer" } } }), false),
            make_tool("discord_send_message", "Send a message to a Discord channel ID.", json!({ "type": "object", "required": ["channel_id", "content"], "properties": { "channel_id": { "type": "string" }, "content": { "type": "string" } } }), true),
        ],
        "telegram" => vec![
            make_tool("telegram_get_updates", "Fetch recent incoming updates/messages received by the Telegram bot.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
            make_tool("telegram_get_chat", "Get metadata for a Telegram chat ID or @username.", json!({ "type": "object", "required": ["chat_id"], "properties": { "chat_id": { "type": "string" } } }), false),
            make_tool("telegram_send_message", "Send a text message to a Telegram chat ID or @channel.", json!({ "type": "object", "required": ["chat_id", "text"], "properties": { "chat_id": { "type": "string" }, "text": { "type": "string" } } }), true),
        ],
        "mattermost" => vec![
            make_tool("mattermost_list_teams", "List Mattermost teams.", json!({ "type": "object", "properties": {} }), false),
            make_tool("mattermost_list_channels", "List channels inside a Mattermost team ID.", json!({ "type": "object", "required": ["team_id"], "properties": { "team_id": { "type": "string" } } }), false),
            make_tool("mattermost_read_posts", "Read recent posts from a Mattermost channel ID.", json!({ "type": "object", "required": ["channel_id"], "properties": { "channel_id": { "type": "string" }, "per_page": { "type": "integer" } } }), false),
            make_tool("mattermost_post_message", "Post a message to a Mattermost channel ID.", json!({ "type": "object", "required": ["channel_id", "message"], "properties": { "channel_id": { "type": "string" }, "message": { "type": "string" } } }), true),
        ],
        "zulip" => vec![
            make_tool("zulip_list_streams", "List Zulip streams.", json!({ "type": "object", "properties": {} }), false),
            make_tool("zulip_get_messages", "Fetch recent Zulip messages (optionally from a stream).", json!({ "type": "object", "properties": { "stream": { "type": "string" }, "num_before": { "type": "integer" } } }), false),
            make_tool("zulip_send_message", "Send a message to a Zulip stream & topic.", json!({ "type": "object", "required": ["stream", "topic", "content"], "properties": { "stream": { "type": "string" }, "topic": { "type": "string" }, "content": { "type": "string" } } }), true),
        ],
        "ntfy" => vec![
            make_tool("ntfy_publish", "Publish a push notification to an ntfy topic.", json!({ "type": "object", "required": ["topic", "message"], "properties": { "topic": { "type": "string" }, "message": { "type": "string" }, "title": { "type": "string" }, "priority": { "type": "string" } } }), true),
        ],
        "pushover" => vec![
            make_tool("pushover_send", "Send a push alert via Pushover.", json!({ "type": "object", "required": ["message"], "properties": { "message": { "type": "string" }, "title": { "type": "string" }, "priority": { "type": "integer" } } }), true),
        ],
        "resend" => vec![
            make_tool("resend_list_domains", "List verified sender domains in Resend.", json!({ "type": "object", "properties": {} }), false),
            make_tool("resend_list_emails", "List recently sent emails in Resend.", json!({ "type": "object", "properties": {} }), false),
            make_tool("resend_send_email", "Send an email via Resend.", json!({ "type": "object", "required": ["from", "to", "subject", "text"], "properties": { "from": { "type": "string" }, "to": { "type": "string" }, "subject": { "type": "string" }, "text": { "type": "string" } } }), true),
        ],
        "sendgrid" => vec![
            make_tool("sendgrid_list_senders", "List verified sender identities in SendGrid.", json!({ "type": "object", "properties": {} }), false),
            make_tool("sendgrid_send_email", "Send a plain-text email via SendGrid.", json!({ "type": "object", "required": ["from", "to", "subject", "text"], "properties": { "from": { "type": "string" }, "to": { "type": "string" }, "subject": { "type": "string" }, "text": { "type": "string" } } }), true),
        ],
        "mailgun" => vec![
            make_tool("mailgun_list_events", "List recent Mailgun delivery/bounce events.", json!({ "type": "object", "properties": { "limit": { "type": "integer" } } }), false),
            make_tool("mailgun_send_email", "Send an email via Mailgun.", json!({ "type": "object", "required": ["from", "to", "subject", "text"], "properties": { "from": { "type": "string" }, "to": { "type": "string" }, "subject": { "type": "string" }, "text": { "type": "string" } } }), true),
        ],
        "zendesk" => vec![
            make_tool("zendesk_search_tickets", "Search Zendesk tickets (e.g. 'status:open').", json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string" } } }), false),
            make_tool("zendesk_get_ticket", "Get a Zendesk ticket by numeric ID.", json!({ "type": "object", "required": ["ticket_id"], "properties": { "ticket_id": { "type": "integer" } } }), false),
            make_tool("zendesk_create_ticket", "Create a Zendesk support ticket.", json!({ "type": "object", "required": ["subject", "body"], "properties": { "subject": { "type": "string" }, "body": { "type": "string" } } }), true),
            make_tool("zendesk_add_comment", "Add a comment to a Zendesk ticket.", json!({ "type": "object", "required": ["ticket_id", "body"], "properties": { "ticket_id": { "type": "integer" }, "body": { "type": "string" }, "public": { "type": "boolean" } } }), true),
        ],
        _ => return None,
    })
}

pub async fn verify(
    client: &Client,
    provider: &str,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
) -> Option<anyhow::Result<VerificationOutcome>> {
    let next_config = config.clone();
    let res = match provider {
        "slack" => async {
            let token = require_token(secrets, "Slack")?;
            let body = send_json(client.post("https://slack.com/api/auth.test").bearer_auth(token), "Slack").await?;
            if body.get("ok").and_then(|v| v.as_bool()) != Some(true) {
                anyhow::bail!("Slack auth failed: {}", body.get("error").and_then(|v| v.as_str()).unwrap_or("unknown_error"));
            }
            let team = body.get("team").and_then(|v| v.as_str());
            let user = body.get("user").and_then(|v| v.as_str());
            let label = match (team, user) { (Some(t), Some(u)) => format!("{t} · @{u}"), (Some(t), None) => t.into(), (None, Some(u)) => format!("@{u}"), _ => "Slack workspace".into() };
            Ok(VerificationOutcome { account_label: label, config: next_config })
        }.await,
        "discord" => async {
            let api = Api::new(require_token(secrets, "Discord")?);
            let body = api.get("/users/@me").await.map_err(|error| match error.downcast_ref::<Refused>() {
                Some(refused) if refused.status == 401 => anyhow::anyhow!(
                    "Discord did not accept the token. Copy the Bot Token from the Bot page of your app. The Client Secret, Client ID and Public Key do not work here."
                ),
                _ => error,
            })?;
            let name = body.get("username").and_then(|v| v.as_str()).unwrap_or("discord-bot");
            Ok(VerificationOutcome { account_label: format!("@{name}"), config: next_config })
        }.await,
        "telegram" => async {
            let token = require_token(secrets, "Telegram")?;
            let body = send_json(client.get(format!("https://api.telegram.org/bot{token}/getMe")), "Telegram").await?;
            if body.get("ok").and_then(|v| v.as_bool()) != Some(true) { anyhow::bail!("Telegram bot verification failed"); }
            let name = body.pointer("/result/username").and_then(|v| v.as_str()).unwrap_or("telegram_bot");
            Ok(VerificationOutcome { account_label: format!("@{name}"), config: next_config })
        }.await,
        "mattermost" => async {
            let base = require_base_url(config, "Mattermost server")?;
            let token = require_token(secrets, "Mattermost")?;
            let body = send_json(client.get(format!("{base}/api/v4/users/me")).bearer_auth(token), "Mattermost").await?;
            let user = body.get("username").and_then(|v| v.as_str()).unwrap_or("user");
            Ok(VerificationOutcome { account_label: format!("@{user}"), config: next_config })
        }.await,
        "zulip" => async {
            let base = require_base_url(config, "Zulip server")?;
            let email = require_username(config, "Zulip email")?;
            let key = require_token(secrets, "Zulip API key")?;
            let body = send_json(client.get(format!("{base}/api/v1/users/me")).basic_auth(email, Some(key)), "Zulip").await?;
            let name = body.get("full_name").or_else(|| body.get("email")).and_then(|v| v.as_str()).unwrap_or("Zulip user");
            Ok(VerificationOutcome { account_label: name.to_string(), config: next_config })
        }.await,
        "ntfy" => async {
            let base = base_url_or(config, "https://ntfy.sh");
            let mut req = client.get(format!("{base}/v1/health"));
            if let Some(tok) = opt_token(secrets) { req = req.bearer_auth(tok); }
            let _ = send_json(req, "ntfy").await?;
            Ok(VerificationOutcome { account_label: base, config: next_config })
        }.await,
        "pushover" => async {
            let token = require_token(secrets, "Pushover app token")?;
            let user = require_secondary(secrets, "Pushover user key")?;
            let body = send_json(client.post("https://api.pushover.net/1/users/validate.json").form(&[("token", token), ("user", user)]), "Pushover").await?;
            if body.get("status").and_then(|v| v.as_i64()) != Some(1) { anyhow::bail!("Pushover validation failed"); }
            Ok(VerificationOutcome { account_label: "Pushover verified".into(), config: next_config })
        }.await,
        "resend" => async {
            let token = require_token(secrets, "Resend")?;
            let body = send_json(client.get("https://api.resend.com/domains").bearer_auth(token), "Resend").await?;
            let count = body.get("data").and_then(|v| v.as_array()).map_or(0, Vec::len);
            Ok(VerificationOutcome { account_label: format!("{count} domains"), config: next_config })
        }.await,
        "sendgrid" => async {
            let token = require_token(secrets, "SendGrid")?;
            let body = send_json(client.get("https://api.sendgrid.com/v3/user/account").bearer_auth(token), "SendGrid").await?;
            let acct = body.get("type").and_then(|v| v.as_str()).unwrap_or("SendGrid");
            Ok(VerificationOutcome { account_label: format!("SendGrid ({acct})"), config: next_config })
        }.await,
        "mailgun" => async {
            let base = base_url_or(config, "https://api.mailgun.net");
            let domain = require_username(config, "Mailgun domain")?;
            let key = require_token(secrets, "Mailgun API key")?;
            let _ = send_json(client.get(format!("{base}/v3/domains/{domain}")).basic_auth("api", Some(key)), "Mailgun").await?;
            Ok(VerificationOutcome { account_label: domain.to_string(), config: next_config })
        }.await,
        "zendesk" => async {
            let base = require_base_url(config, "Zendesk URL")?;
            let email = require_username(config, "Zendesk agent email")?;
            let token = require_token(secrets, "Zendesk API token")?;
            let body = send_json(client.get(format!("{base}/api/v2/users/me.json")).basic_auth(format!("{email}/token"), Some(token)), "Zendesk").await?;
            let name = body.pointer("/user/email").or_else(|| body.pointer("/user/name")).and_then(|v| v.as_str()).unwrap_or("Zendesk");
            Ok(VerificationOutcome { account_label: name.to_string(), config: next_config })
        }.await,
        _ => return None,
    };
    Some(res)
}

pub async fn execute(
    client: &Client,
    _provider: &str,
    tool_name: &str,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
    args: &Value,
) -> Option<anyhow::Result<Value>> {
    let token = opt_token(secrets);
    let res = match tool_name {
        "slack_list_channels" => async {
            let token = token.context("Slack token missing")?;
            let limit = int_arg(args, "limit", 20, 1, 50);
            let val = send_json(client.get(format!("https://slack.com/api/conversations.list?limit={limit}&types=public_channel,private_channel")).bearer_auth(token), "Slack").await?;
            if val.get("ok").and_then(|v| v.as_bool()) != Some(true) { anyhow::bail!("Slack error: {}", val.get("error").and_then(|v| v.as_str()).unwrap_or("unknown")); }
            let channels: Vec<Value> = val.get("channels").and_then(|v| v.as_array()).into_iter().flatten().map(|c| json!({
                "id": c.get("id"), "name": c.get("name"), "is_private": c.get("is_private"), "topic": c.pointer("/topic/value"),
            })).collect();
            Ok(json!({ "channels": channels }))
        }.await,
        "slack_read_history" => async {
            let token = token.context("Slack token missing")?;
            let channel_id = validate_path_id(str_arg(args, "channel_id")?)?;
            let limit = int_arg(args, "limit", 15, 1, 30);
            let mut url = Url::parse("https://slack.com/api/conversations.history")?;
            url.query_pairs_mut().append_pair("channel", &channel_id).append_pair("limit", &limit.to_string());
            let val = send_json(client.get(url).bearer_auth(token), "Slack").await?;
            if val.get("ok").and_then(|v| v.as_bool()) != Some(true) { anyhow::bail!("Slack error: {}", val.get("error").and_then(|v| v.as_str()).unwrap_or("unknown")); }
            let messages: Vec<Value> = val.get("messages").and_then(|v| v.as_array()).into_iter().flatten().map(|m| json!({ "user": m.get("user"), "text": m.get("text"), "ts": m.get("ts") })).collect();
            Ok(json!({ "channel_id": channel_id, "messages": messages }))
        }.await,
        "slack_post_message" => async {
            let token = token.context("Slack token missing")?;
            let val = send_json(client.post("https://slack.com/api/chat.postMessage").bearer_auth(token).json(&json!({ "channel": str_arg(args, "channel_id")?, "text": str_arg(args, "text")? })), "Slack").await?;
            if val.get("ok").and_then(|v| v.as_bool()) != Some(true) { anyhow::bail!("Slack error: {}", val.get("error").and_then(|v| v.as_str()).unwrap_or("unknown")); }
            Ok(json!({ "ok": true, "channel": val.get("channel"), "ts": val.get("ts") }))
        }.await,
        "discord_list_guilds" => async {
            Api::new(token.context("Discord token missing")?).get("/users/@me/guilds").await
        }.await,
        "discord_list_channels" => async {
            let gid = validate_path_id(str_arg(args, "guild_id")?)?;
            Api::new(token.context("Discord token missing")?).get(&format!("/guilds/{gid}/channels")).await
        }.await,
        "discord_read_messages" => async {
            let cid = validate_path_id(str_arg(args, "channel_id")?)?;
            let limit = int_arg(args, "limit", 15, 1, 50);
            Api::new(token.context("Discord token missing")?).get(&format!("/channels/{cid}/messages?limit={limit}")).await
        }.await,
        "discord_send_message" => async {
            let cid = validate_path_id(str_arg(args, "channel_id")?)?;
            let api = Api::new(token.context("Discord token missing")?);
            let ids = api.send(&cid, str_arg(args, "content")?, None, json!([])).await?;
            Ok(json!({ "ok": true, "message_ids": ids }))
        }.await,
        "telegram_get_updates" => async {
            let tok = token.context("Telegram token missing")?;
            let limit = int_arg(args, "limit", 15, 1, 50);
            send_json(client.get(format!("https://api.telegram.org/bot{tok}/getUpdates?limit={limit}")), "Telegram").await
        }.await,
        "telegram_get_chat" => async {
            let tok = token.context("Telegram token missing")?;
            send_json(client.get(format!("https://api.telegram.org/bot{tok}/getChat")).query(&[("chat_id", str_arg(args, "chat_id")?)]), "Telegram").await
        }.await,
        "telegram_send_message" => async {
            let tok = token.context("Telegram token missing")?;
            send_json(client.post(format!("https://api.telegram.org/bot{tok}/sendMessage")).json(&json!({ "chat_id": str_arg(args, "chat_id")?, "text": str_arg(args, "text")? })), "Telegram").await
        }.await,
        "mattermost_list_teams" => async {
            let base = require_base_url(config, "Mattermost server")?;
            send_json(client.get(format!("{base}/api/v4/users/me/teams")).bearer_auth(token.context("Mattermost token missing")?), "Mattermost").await
        }.await,
        "mattermost_list_channels" => async {
            let base = require_base_url(config, "Mattermost server")?;
            let tid = validate_path_id(str_arg(args, "team_id")?)?;
            send_json(client.get(format!("{base}/api/v4/users/me/teams/{tid}/channels")).bearer_auth(token.context("Mattermost token missing")?), "Mattermost").await
        }.await,
        "mattermost_read_posts" => async {
            let base = require_base_url(config, "Mattermost server")?;
            let cid = validate_path_id(str_arg(args, "channel_id")?)?;
            let per = int_arg(args, "per_page", 20, 1, 50);
            send_json(client.get(format!("{base}/api/v4/channels/{cid}/posts?per_page={per}")).bearer_auth(token.context("Mattermost token missing")?), "Mattermost").await
        }.await,
        "mattermost_post_message" => async {
            let base = require_base_url(config, "Mattermost server")?;
            send_json(client.post(format!("{base}/api/v4/posts")).bearer_auth(token.context("Mattermost token missing")?).json(&json!({ "channel_id": str_arg(args, "channel_id")?, "message": str_arg(args, "message")? })), "Mattermost").await
        }.await,
        "zulip_list_streams" => async {
            let base = require_base_url(config, "Zulip server")?;
            let email = require_username(config, "Zulip email")?;
            let key = token.context("Zulip API key missing")?;
            send_json(client.get(format!("{base}/api/v1/streams")).basic_auth(email, Some(key)), "Zulip").await
        }.await,
        "zulip_get_messages" => async {
            let base = require_base_url(config, "Zulip server")?;
            let email = require_username(config, "Zulip email")?;
            let key = token.context("Zulip API key missing")?;
            let n = int_arg(args, "num_before", 15, 1, 40);
            let mut url = Url::parse(&format!("{base}/api/v1/messages"))?;
            {
                let mut q = url.query_pairs_mut();
                q.append_pair("anchor", "newest").append_pair("num_before", &n.to_string()).append_pair("num_after", "0");
                if let Some(s) = str_arg_opt(args, "stream").filter(|s| !s.trim().is_empty()) {
                    q.append_pair("narrow", &json!([{ "operator": "stream", "operand": s }]).to_string());
                }
            }
            send_json(client.get(url).basic_auth(email, Some(key)), "Zulip").await
        }.await,
        "zulip_send_message" => async {
            let base = require_base_url(config, "Zulip server")?;
            let email = require_username(config, "Zulip email")?;
            let key = token.context("Zulip API key missing")?;
            send_json(client.post(format!("{base}/api/v1/messages")).basic_auth(email, Some(key)).form(&[
                ("type", "stream"), ("to", str_arg(args, "stream")?), ("topic", str_arg(args, "topic")?), ("content", str_arg(args, "content")?),
            ]), "Zulip").await
        }.await,
        "ntfy_publish" => async {
            let base = base_url_or(config, "https://ntfy.sh");
            let topic = validate_path_id(str_arg(args, "topic")?)?;
            let mut req = client.post(format!("{base}/{topic}")).body(str_arg(args, "message")?.to_string());
            if let Some(tok) = token { req = req.bearer_auth(tok); }
            if let Some(title) = str_arg_opt(args, "title").filter(|s| !s.trim().is_empty()) { req = req.header("Title", title); }
            if let Some(prio) = str_arg_opt(args, "priority").filter(|s| !s.trim().is_empty()) { req = req.header("Priority", prio); }
            let resp = req.send().await?;
            if !resp.status().is_success() { return Err(error_text(resp, "ntfy").await); }
            Ok(resp.json().await.unwrap_or_else(|_| json!({ "published": true, "topic": topic })))
        }.await,
        "pushover_send" => async {
            let tok = require_token(secrets, "Pushover app token")?;
            let user = require_secondary(secrets, "Pushover user key")?;
            let prio = int_arg(args, "priority", 0, -2, 1).to_string();
            let mut form = vec![("token", tok), ("user", user), ("message", str_arg(args, "message")?), ("priority", prio.as_str())];
            if let Some(title) = str_arg_opt(args, "title").filter(|s| !s.trim().is_empty()) { form.push(("title", title)); }
            send_json(client.post("https://api.pushover.net/1/messages.json").form(&form), "Pushover").await
        }.await,
        "resend_list_domains" => async {
            send_json(client.get("https://api.resend.com/domains").bearer_auth(token.context("Resend token missing")?), "Resend").await
        }.await,
        "resend_list_emails" => async {
            send_json(client.get("https://api.resend.com/emails").bearer_auth(token.context("Resend token missing")?), "Resend").await
        }.await,
        "resend_send_email" => async {
            send_json(client.post("https://api.resend.com/emails").bearer_auth(token.context("Resend token missing")?).json(&json!({
                "from": str_arg(args, "from")?, "to": [str_arg(args, "to")?], "subject": str_arg(args, "subject")?, "text": str_arg(args, "text")?,
            })), "Resend").await
        }.await,
        "sendgrid_list_senders" => async {
            send_json(client.get("https://api.sendgrid.com/v3/verified_senders").bearer_auth(token.context("SendGrid token missing")?), "SendGrid").await
        }.await,
        "sendgrid_send_email" => async {
            send_empty(client.post("https://api.sendgrid.com/v3/mail/send").bearer_auth(token.context("SendGrid token missing")?).json(&json!({
                "personalizations": [{ "to": [{ "email": str_arg(args, "to")? }] }],
                "from": { "email": str_arg(args, "from")? },
                "subject": str_arg(args, "subject")?,
                "content": [{ "type": "text/plain", "value": str_arg(args, "text")? }]
            })), "SendGrid").await?;
            Ok(json!({ "sent": true }))
        }.await,
        "mailgun_list_events" => async {
            let base = base_url_or(config, "https://api.mailgun.net");
            let domain = require_username(config, "Mailgun domain")?;
            let key = token.context("Mailgun API key missing")?;
            let limit = int_arg(args, "limit", 20, 1, 50);
            send_json(client.get(format!("{base}/v3/{domain}/events?limit={limit}")).basic_auth("api", Some(key)), "Mailgun").await
        }.await,
        "mailgun_send_email" => async {
            let base = base_url_or(config, "https://api.mailgun.net");
            let domain = require_username(config, "Mailgun domain")?;
            let key = token.context("Mailgun API key missing")?;
            send_json(client.post(format!("{base}/v3/{domain}/messages")).basic_auth("api", Some(key)).form(&[
                ("from", str_arg(args, "from")?), ("to", str_arg(args, "to")?), ("subject", str_arg(args, "subject")?), ("text", str_arg(args, "text")?),
            ]), "Mailgun").await
        }.await,
        "zendesk_search_tickets" => async {
            let base = require_base_url(config, "Zendesk URL")?;
            let email = require_username(config, "Zendesk agent email")?;
            let key = token.context("Zendesk token missing")?;
            let mut url = Url::parse(&format!("{base}/api/v2/search.json"))?;
            url.query_pairs_mut().append_pair("query", &format!("type:ticket {}", str_arg(args, "query")?));
            send_json(client.get(url).basic_auth(format!("{email}/token"), Some(key)), "Zendesk").await
        }.await,
        "zendesk_get_ticket" => async {
            let base = require_base_url(config, "Zendesk URL")?;
            let email = require_username(config, "Zendesk agent email")?;
            let key = token.context("Zendesk token missing")?;
            let id = args.get("ticket_id").and_then(|v| v.as_i64()).context("ticket_id required")?;
            send_json(client.get(format!("{base}/api/v2/tickets/{id}.json")).basic_auth(format!("{email}/token"), Some(key)), "Zendesk").await
        }.await,
        "zendesk_create_ticket" => async {
            let base = require_base_url(config, "Zendesk URL")?;
            let email = require_username(config, "Zendesk agent email")?;
            let key = token.context("Zendesk token missing")?;
            send_json(client.post(format!("{base}/api/v2/tickets.json")).basic_auth(format!("{email}/token"), Some(key)).json(&json!({
                "ticket": { "subject": str_arg(args, "subject")?, "comment": { "body": str_arg(args, "body")? } }
            })), "Zendesk").await
        }.await,
        "zendesk_add_comment" => async {
            let base = require_base_url(config, "Zendesk URL")?;
            let email = require_username(config, "Zendesk agent email")?;
            let key = token.context("Zendesk token missing")?;
            let id = args.get("ticket_id").and_then(|v| v.as_i64()).context("ticket_id required")?;
            let is_public = args.get("public").and_then(|v| v.as_bool()).unwrap_or(false);
            send_json(client.put(format!("{base}/api/v2/tickets/{id}.json")).basic_auth(format!("{email}/token"), Some(key)).json(&json!({
                "ticket": { "comment": { "body": str_arg(args, "body")?, "public": is_public } }
            })), "Zendesk").await
        }.await,
        _ => return None,
    };
    Some(res)
}
