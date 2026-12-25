//! Data-driven REST connectors. Each entry in `catalog/*.toml` becomes a connector with
//! its own tools, credential check and compact results, without any provider-specific code.

mod spec;

use anyhow::Context;
use reqwest::{Client, RequestBuilder};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::LazyLock;
use url::Url;

use crate::connectors::http::{
    encode_path_segment, require_token, require_username, same_host_client, send_value,
    validate_http_url,
};
use crate::connectors::providers::{ProviderToolSpec, VerificationOutcome, make_tool};
use crate::connectors::{ConnectorCatalogEntry, ConnectorConfig, ConnectorSecrets};
use spec::{Auth, BaseUrl, BodyKind, Connector, Kind, Place, Second, Tool};

const FILES: [&str; 7] = [
    include_str!("catalog/knowledge.toml"),
    include_str!("catalog/developer.toml"),
    include_str!("catalog/productivity.toml"),
    include_str!("catalog/business.toml"),
    include_str!("catalog/cloud.toml"),
    include_str!("catalog/home.toml"),
    include_str!("catalog/media.toml"),
];

// The files are part of the binary, so a mistake here is a build defect caught by tests.
static CONNECTORS: LazyLock<Vec<Connector>> = LazyLock::new(|| {
    FILES
        .iter()
        .flat_map(|raw| spec::parse(raw).expect("valid embedded connector catalog"))
        .collect()
});
static BY_ID: LazyLock<HashMap<&'static str, &'static Connector>> =
    LazyLock::new(|| CONNECTORS.iter().map(|c| (c.id.as_str(), c)).collect());

pub fn catalog() -> Vec<ConnectorCatalogEntry> {
    CONNECTORS.iter().map(Connector::entry).collect()
}

pub fn tools(provider: &str) -> Option<Vec<ProviderToolSpec>> {
    let connector = BY_ID.get(provider)?;
    Some(
        connector
            .tools
            .iter()
            .map(|t| make_tool(&t.name, &t.description, t.schema(), t.is_write))
            .collect(),
    )
}

pub async fn verify(
    client: &Client,
    provider: &str,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
) -> Option<anyhow::Result<VerificationOutcome>> {
    let connector = BY_ID.get(provider)?;
    Some(check(client, connector, secrets, config).await)
}

async fn check(
    client: &Client,
    connector: &Connector,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
) -> anyhow::Result<VerificationOutcome> {
    let mut label = match (&connector.verify, connector.auth.required()) {
        (Some(_), _) => connector.name.clone(),
        (None, true) => {
            // No harmless endpoint can check this key. At least require one.
            require_token(secrets, &connector.name)?;
            format!("{} · key saved", connector.name)
        }
        (None, false) => format!("Public · {}", connector.name),
    };
    if let Some(path) = &connector.verify {
        let url = Url::parse(&format!("{}{path}", connector.base(config)?))?;
        let request = authorize(client, connector, secrets, config, false, |c| c.get(url))?;
        let value = send_value(request, &connector.name).await?;
        let account = connector
            .account
            .as_deref()
            .and_then(|p| value.pointer(p))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(account) = account {
            label = account.chars().take(200).collect();
        }
    }
    Ok(VerificationOutcome {
        account_label: label,
        config: config.clone(),
    })
}

pub async fn execute(
    client: &Client,
    provider: &str,
    tool_name: &str,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
    args: &Value,
) -> Option<anyhow::Result<Value>> {
    let connector = BY_ID.get(provider)?;
    let tool = connector.tools.iter().find(|t| t.name == tool_name)?;
    Some(call(client, connector, tool, secrets, config, args).await)
}

async fn call(
    client: &Client,
    connector: &Connector,
    tool: &Tool,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
    args: &Value,
) -> anyhow::Result<Value> {
    let prepared = prepare(connector, tool, config, args)?;
    let mut request = authorize(client, connector, secrets, config, tool.use_second, |c| {
        c.request(tool.method.clone(), prepared.url)
    })?;
    for (name, value) in &tool.headers {
        request = request.header(name, value);
    }
    if !prepared.body.is_empty() {
        request = match tool.body {
            BodyKind::Json => request.json(&prepared.body),
            BodyKind::Form => request.form(
                &prepared
                    .body
                    .iter()
                    .map(|(k, v)| (k.as_str(), plain(v)))
                    .collect::<Vec<_>>(),
            ),
        };
    }
    let mut value = send_value(request, &connector.name).await?;
    if matches!(connector.auth, Auth::Query(_) | Auth::OptionalQuery(_))
        && let Some(token) = crate::connectors::http::opt_token(secrets)
    {
        redact(&mut value, token);
    }
    Ok(tool.shape(value))
}

/// Services with keys in the query string tend to repeat them in "next page" links.
fn redact(value: &mut Value, token: &str) {
    match value {
        Value::String(s) if s.contains(token) => *s = s.replace(token, "[key]"),
        Value::Array(items) => items.iter_mut().for_each(|v| redact(v, token)),
        Value::Object(map) => map.values_mut().for_each(|v| redact(v, token)),
        _ => {}
    }
}

struct Prepared {
    url: Url,
    body: Map<String, Value>,
}

fn prepare(
    connector: &Connector,
    tool: &Tool,
    config: &ConnectorConfig,
    args: &Value,
) -> anyhow::Result<Prepared> {
    let mut path = tool.path.clone();
    let mut query: Vec<(String, String)> = Vec::new();
    let mut body = Value::Object(Map::new());
    let has_body = tool.sends_body();
    let now = || chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);

    for (key, value) in &tool.fixed {
        let value = if value == "$now" { json!(now()) } else { value.clone() };
        if has_body {
            set_nested(&mut body, key, value);
        } else {
            query.push((key.clone(), plain(&value)));
        }
    }
    for param in &tool.params {
        let Some(value) = param.read(args)? else {
            continue;
        };
        if matches!(param.place, Place::Path | Place::Both) {
            let raw = plain(&value);
            let encoded = match param.kind {
                Kind::PathList => path_segments(&raw)?,
                Kind::GoModule => path_segments(&escape_go_module(&raw))?,
                _ => path_segment(&raw)?,
            };
            path = path.replace(&format!("{{{}}}", param.name), &encoded);
        }
        if param.place != Place::Path {
            if has_body {
                set_nested(&mut body, &param.wire, value);
            } else {
                query.push((param.wire.clone(), plain(&value)));
            }
        }
    }
    // Idempotency keys belong to the request, not to the model.
    path = path.replace("{txn}", &uuid::Uuid::now_v7().simple().to_string());

    let target = if path.starts_with("https://") {
        path
    } else {
        format!("{}{path}", connector.base(config)?)
    };
    let mut url = Url::parse(&target).context("build request URL")?;
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query);
    }
    let Value::Object(body) = body else {
        unreachable!("the request body starts as an object")
    };
    Ok(Prepared { url, body })
}

/// Applies the connector's credentials. Keys in custom headers and query strings are not
/// removed on a redirect the way `Authorization` is, so those never leave the first host.
fn authorize(
    client: &Client,
    connector: &Connector,
    secrets: &ConnectorSecrets,
    config: &ConnectorConfig,
    use_second: bool,
    build: impl FnOnce(&Client) -> RequestBuilder,
) -> anyhow::Result<RequestBuilder> {
    let public = connector.auth == Auth::None;
    let mut request = build(if public { client } else { same_host_client() });
    for (name, value) in &connector.headers {
        request = request.header(name, value);
    }
    let token = if use_second {
        Some(crate::connectors::http::require_secondary(
            secrets,
            connector.second_label.as_deref().unwrap_or("Second token"),
        )?)
    } else if connector.auth.required() {
        Some(require_token(secrets, &connector.name)?)
    } else {
        crate::connectors::http::opt_token(secrets).or(connector.auth_default.as_deref())
    };
    if let Some(token) = token {
        request = match &connector.auth {
            Auth::None => request,
            Auth::Bearer => request.bearer_auth(token),
            Auth::Header(name) | Auth::OptionalHeader(name) => request.header(name, token),
            Auth::Prefix(word) if word.ends_with('=') => {
                request.header("Authorization", format!("{word}{token}"))
            }
            Auth::Prefix(word) => request.header("Authorization", format!("{word} {token}")),
            Auth::Query(name) | Auth::OptionalQuery(name) => request.query(&[(name, token)]),
            Auth::Basic => {
                request.basic_auth(require_username(config, "Username")?, Some(token))
            }
            Auth::BasicToken(password) => request.basic_auth(token, Some(password)),
        };
    }
    if let Some(Second::Header(name)) = &connector.second {
        let label = connector.second_label.as_deref().unwrap_or("Second key");
        request = request.header(name, crate::connectors::http::require_secondary(secrets, label)?);
    }
    Ok(request)
}

impl Connector {
    fn base(&self, config: &ConnectorConfig) -> anyhow::Result<String> {
        let custom = config
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && self.base_url != BaseUrl::Fixed);
        let base = custom
            .or(self.base.as_deref())
            .with_context(|| format!("{} URL is required", self.name))?;
        Ok(validate_http_url(base)?.trim_end_matches('/').to_owned())
    }
}

fn path_segment(raw: &str) -> anyhow::Result<String> {
    let raw = raw.trim();
    // Encoded dots still count as dot segments, which would climb out of the endpoint.
    anyhow::ensure!(
        !raw.is_empty() && raw != "." && raw != ".." && !raw.chars().any(char::is_control),
        "invalid identifier"
    );
    Ok(encode_path_segment(raw))
}

fn path_segments(raw: &str) -> anyhow::Result<String> {
    let parts: Vec<_> = raw
        .trim()
        .trim_matches('/')
        .split('/')
        .map(path_segment)
        .collect::<anyhow::Result<_>>()?;
    Ok(parts.join("/"))
}

/// The Go module proxy writes capital letters as `!` and the lowercase letter.
fn escape_go_module(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        if c.is_ascii_uppercase() {
            out.push('!');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

fn plain(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Array(items) => items.iter().map(plain).collect::<Vec<_>>().join(","),
        other => other.to_string(),
    }
}

/// Writes `a.b.0.c` into nested objects and arrays.
fn set_nested(target: &mut Value, path: &str, value: Value) {
    let mut slot = target;
    for part in path.split('.') {
        slot = match part.parse::<usize>() {
            Ok(index) => {
                if !slot.is_array() {
                    *slot = json!([]);
                }
                let items = slot.as_array_mut().expect("just created");
                while items.len() <= index {
                    items.push(Value::Null);
                }
                &mut items[index]
            }
            Err(_) => {
                if !slot.is_object() {
                    *slot = json!({});
                }
                slot.as_object_mut()
                    .expect("just created")
                    .entry(part)
                    .or_insert(Value::Null)
            }
        };
    }
    *slot = value;
}

#[cfg(test)]
mod tests;
