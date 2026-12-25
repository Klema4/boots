//! The parts of Discord's REST API that Boots needs.

use anyhow::{Context, Result, bail};
use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use std::{sync::OnceLock, time::Duration};

/// Discord may block requests without this form of the header.
const USER_AGENT: &str = "DiscordBot (https://github.com/Klema4/boots, 0.1)";
/// Discord accepts 2000 characters.
const MESSAGE_CHARS: usize = 1900;

pub(super) static BASE: OnceLock<String> = OnceLock::new();

fn base() -> &'static str {
    BASE.get_or_init(|| {
        std::env::var("BOOTS_DISCORD_API").unwrap_or_else(|_| "https://discord.com/api/v10".into())
    })
}

#[derive(Clone)]
pub struct Api {
    token: String,
}

#[derive(Debug, thiserror::Error)]
#[error("Discord: {message} (HTTP {status})")]
pub struct Refused {
    pub status: StatusCode,
    message: String,
}

impl Api {
    pub fn new(token: &str) -> Self {
        let token = token.trim();
        Self {
            token: token.strip_prefix("Bot ").unwrap_or(token).trim().into(),
        }
    }

    pub(super) fn token(&self) -> &str {
        &self.token
    }

    pub async fn get(&self, path: &str) -> Result<Value> {
        self.call(Method::GET, path, None).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.call(Method::POST, path, Some(body)).await
    }

    pub async fn patch(&self, path: &str, body: Value) -> Result<Value> {
        self.call(Method::PATCH, path, Some(body)).await
    }

    pub async fn put(&self, path: &str, body: Value) -> Result<Value> {
        self.call(Method::PUT, path, Some(body)).await
    }

    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> Result<Value> {
        let client = crate::connectors::http::http_client();
        for _ in 0..4 {
            let mut request = client
                .request(method.clone(), format!("{}{path}", base()))
                .header(header::USER_AGENT, USER_AGENT)
                .header(header::AUTHORIZATION, format!("Bot {}", self.token));
            if let Some(body) = &body {
                request = request.json(body);
            }
            // The path of an interaction contains its secret token.
            let response = request
                .send()
                .await
                .map_err(reqwest::Error::without_url)
                .context("reach Discord")?;
            let status = response.status();
            if status == StatusCode::NO_CONTENT {
                return Ok(Value::Null);
            }
            let body: Value = response.json().await.unwrap_or_default();
            if status.is_success() {
                return Ok(body);
            }
            if status == StatusCode::TOO_MANY_REQUESTS {
                let wait = body["retry_after"].as_f64().unwrap_or(1.);
                if wait <= 30. {
                    tokio::time::sleep(Duration::from_secs_f64(wait.max(0.05))).await;
                    continue;
                }
            }
            let message = body["message"].as_str().unwrap_or("request failed").into();
            return Err(Refused { status, message }.into());
        }
        bail!("Discord is limiting requests. Try again later.")
    }

    /// Posts a text of any length and returns the ids of the messages.
    pub async fn send(
        &self,
        channel: &str,
        text: &str,
        reply_to: Option<&str>,
        components: Value,
    ) -> Result<Vec<String>> {
        let parts = split(text);
        let last = parts.len() - 1;
        let mut ids = Vec::with_capacity(parts.len());
        for (i, part) in parts.into_iter().enumerate() {
            let mut body = message(&part);
            if let Some(id) = reply_to.filter(|_| i == 0) {
                body["message_reference"] = json!({"message_id": id, "fail_if_not_exists": false});
            }
            if i == last {
                body["components"] = components.clone();
            }
            let sent = self.post(&format!("/channels/{channel}/messages"), body).await?;
            ids.extend(sent["id"].as_str().map(str::to_owned));
        }
        Ok(ids)
    }
}

/// A message that never notifies anyone, whatever the model writes.
pub(super) fn message(text: &str) -> Value {
    json!({"content": text, "allowed_mentions": {"parse": []}, "components": []})
}

pub(super) fn is_refused(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<Refused>()
        .is_some_and(|e| e.status.is_client_error())
}

/// Splits a text at line ends. A code block that continues in the next part is closed and
/// opened again. The result has at least one part.
pub(super) fn split(text: &str) -> Vec<String> {
    // Discord does not say how it counts emoji, so count them as two.
    let len = |text: &str| text.encode_utf16().count();
    let mut parts = Vec::new();
    let mut part = String::new();
    let mut fence: Option<String> = None;
    let push = |part: &mut String, line: &str| {
        if !part.is_empty() {
            part.push('\n');
        }
        part.push_str(line);
    };
    for line in text.trim().lines() {
        let mut rest = line;
        loop {
            let mut end = 0;
            let mut used = 0;
            for c in rest.chars() {
                used += c.len_utf16();
                if used > MESSAGE_CHARS - 100 {
                    break;
                }
                end += c.len_utf8();
            }
            if end < rest.len()
                && let Some(space) = rest[..end].rfind(' ').filter(|space| *space > end / 2)
            {
                end = space + 1;
            }
            let (piece, next) = rest.split_at(end);
            if !part.is_empty() && len(&part) + len(piece) + 1 > MESSAGE_CHARS {
                if fence.is_some() {
                    part.push_str("\n```");
                }
                parts.push(std::mem::take(&mut part));
                if let Some(open) = &fence {
                    part.push_str(open);
                }
            }
            push(&mut part, piece);
            rest = next;
            if rest.is_empty() {
                break;
            }
        }
        if line.trim_start().starts_with("```") {
            fence = match fence {
                Some(_) => None,
                None => Some(line.trim().chars().take(40).collect()),
            };
        }
    }
    parts.push(part);
    parts
}

#[test]
fn long_texts_are_split_without_breaking_code() {
    assert_eq!(split("Ahoj\n\nsvěte"), ["Ahoj\n\nsvěte"]);
    assert_eq!(split(""), [""]);
    let code = format!("Kód:\n```rust\n{}```\nKonec", "let číslo = 1;\n".repeat(400));
    let parts = split(&code);
    assert!(parts.len() > 2);
    for part in &parts {
        assert!(part.encode_utf16().count() <= 2000);
        assert_eq!(part.matches("```").count() % 2, 0, "{part}");
    }
    assert!(parts[1].starts_with("```rust\nlet číslo"));
    assert!(parts.last().unwrap().ends_with("Konec"));
    let emoji = "🎉".repeat(3000);
    let parts = split(&emoji);
    assert!(parts.iter().all(|p| p.encode_utf16().count() <= 2000));
    assert_eq!(parts.concat(), emoji);
    let words = "slovo ".repeat(1000);
    assert!(split(&words).iter().all(|p| p.starts_with("slovo")));
}
