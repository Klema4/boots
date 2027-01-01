//! HTTP clients with limits for size, time and addresses.

use anyhow::Context;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Client, RequestBuilder, Response, redirect::Policy};
use serde_json::Value;
use std::net::IpAddr;
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use url::Url;

use crate::connectors::{ConnectorConfig, ConnectorSecrets};

pub const USER_AGENT: &str = "Boots/0.1 (self-hosted assistant; +https://github.com/Klema4/boots)";

/// Largest response read into memory. Tool output is cut far below this anyway.
const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

fn client_builder() -> reqwest::ClientBuilder {
    Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .pool_idle_timeout(Duration::from_secs(90))
        .tcp_keepalive(Duration::from_secs(60))
        .user_agent(USER_AGENT)
}

/// Shared client for connector APIs. Clones reuse one connection pool, so repeated calls
/// skip the TCP and TLS handshakes.
pub fn http_client() -> Client {
    static CLIENT: LazyLock<Client> =
        LazyLock::new(|| client_builder().build().expect("HTTP client"));
    CLIENT.clone()
}

/// For requests carrying keys in custom headers or the query string. reqwest only removes
/// `Authorization` on a cross-host redirect, so other hosts are not followed at all.
pub fn same_host_client() -> &'static Client {
    static CLIENT: LazyLock<Client> = LazyLock::new(|| {
        client_builder()
            .redirect(Policy::custom(|attempt| {
                let origin = |u: &Url| (u.scheme() == "https", u.host_str().map(str::to_owned));
                let first = attempt.previous().first().map(origin);
                let next = origin(attempt.url());
                let safe = first.is_some_and(|f| f.1 == next.1 && (next.0 || !f.0));
                if attempt.previous().len() > 5 || !safe {
                    attempt.stop()
                } else {
                    attempt.follow()
                }
            }))
            .build()
            .expect("HTTP client")
    });
    &CLIENT
}

/// For URLs chosen by a model or a remote server. Every address is checked after DNS
/// resolution and again on each redirect, so a public name cannot point into the local network.
pub fn public_client() -> &'static Client {
    static CLIENT: LazyLock<Client> = LazyLock::new(|| {
        client_builder()
            .dns_resolver(Arc::new(PublicResolver))
            .redirect(Policy::custom(|attempt| {
                if attempt.previous().len() > 5 {
                    attempt.error("too many redirects")
                } else if validate_public_fetch_url(attempt.url().as_str()).is_err() {
                    attempt.error("redirect to a private address")
                } else {
                    attempt.follow()
                }
            }))
            .build()
            .expect("HTTP client")
    });
    &CLIENT
}

/// Credentials must never follow a redirect. Custom hosts are also resolved
/// here (not by a proxy), with private addresses filtered on each connection.
pub(crate) fn provider_client(custom: bool) -> Client {
    fn build(custom: bool) -> Client {
        let mut builder = Client::builder()
            .connect_timeout(Duration::from_secs(12))
            .read_timeout(Duration::from_secs(180))
            .redirect(Policy::none())
            .user_agent(USER_AGENT);
        if custom {
            builder = builder
                .https_only(true)
                .no_proxy()
                .dns_resolver(Arc::new(PublicResolver));
        }
        builder.build().expect("provider client")
    }
    static API: LazyLock<Client> = LazyLock::new(|| build(false));
    static CUSTOM: LazyLock<Client> = LazyLock::new(|| build(true));
    if custom { CUSTOM.clone() } else { API.clone() }
}

/// Client for model providers. Replies can take minutes, so only silence is limited.
pub fn model_client() -> Client {
    static CLIENT: LazyLock<Client> = LazyLock::new(|| {
        Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(300))
            .pool_idle_timeout(Duration::from_secs(90))
            .tcp_keepalive(Duration::from_secs(60))
            .user_agent(USER_AGENT)
            .build()
            .expect("HTTP client")
    });
    CLIENT.clone()
}

/// Credentials may only go to the exact endpoint selected by the owner.
pub fn vault_client() -> &'static Client {
    static CLIENT: LazyLock<Client> = LazyLock::new(|| {
        client_builder()
            .https_only(true)
            .no_proxy()
            .dns_resolver(Arc::new(PublicResolver))
            .redirect(Policy::none())
            .build()
            .expect("vault HTTP client")
    });
    &CLIENT
}

struct PublicResolver;

impl reqwest::dns::Resolve for PublicResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        Box::pin(async move {
            let found: Vec<_> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|addr| !is_private_ip(addr.ip()))
                .collect();
            if found.is_empty() {
                return Err("the host has no public address".into());
            }
            Ok(Box::new(found.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

async fn send(req: RequestBuilder, label: &str) -> anyhow::Result<Response> {
    // The URL may contain an API key and errors reach both the log and the model.
    let resp = req
        .send()
        .await
        .map_err(reqwest::Error::without_url)
        .with_context(|| format!("reach {label}"))?;
    if !resp.status().is_success() {
        return Err(error_text(resp, label).await);
    }
    Ok(resp)
}

pub(crate) async fn read_limited(mut resp: Response, label: &str) -> anyhow::Result<Vec<u8>> {
    let mut body = Vec::with_capacity(
        resp.content_length().unwrap_or(0).min(MAX_RESPONSE_BYTES as u64) as usize,
    );
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(reqwest::Error::without_url)
        .with_context(|| format!("read {label} response"))?
    {
        anyhow::ensure!(
            body.len() + chunk.len() <= MAX_RESPONSE_BYTES,
            "{label} response is too large"
        );
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

pub fn truncate_chars(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        None => text.to_string(),
        Some((end, _)) => format!("{}…", &text[..end]),
    }
}

pub async fn error_text(resp: Response, label: &str) -> anyhow::Error {
    let status = resp.status();
    let body = read_limited(resp, label).await.unwrap_or_default();
    let snippet = truncate_chars(String::from_utf8_lossy(&body).trim(), 240);
    if snippet.is_empty() {
        anyhow::anyhow!("{label} returned HTTP {status}")
    } else {
        anyhow::anyhow!("{label} returned HTTP {status}: {snippet}")
    }
}

pub async fn send_json(req: RequestBuilder, label: &str) -> anyhow::Result<Value> {
    let body = read_limited(send(req, label).await?, label).await?;
    serde_json::from_slice(&body).with_context(|| format!("decode {label} JSON response"))
}

/// JSON when the service returned JSON, otherwise its text. An empty reply means success.
pub async fn send_value(req: RequestBuilder, label: &str) -> anyhow::Result<Value> {
    let body = read_limited(send(req, label).await?, label).await?;
    if body.iter().all(u8::is_ascii_whitespace) {
        return Ok(serde_json::json!({ "ok": true }));
    }
    Ok(serde_json::from_slice(&body)
        .unwrap_or_else(|_| serde_json::json!({ "text": String::from_utf8_lossy(&body) })))
}

pub async fn send_text(req: RequestBuilder, label: &str) -> anyhow::Result<String> {
    let body = read_limited(send(req, label).await?, label).await?;
    Ok(String::from_utf8_lossy(&body).into_owned())
}

pub async fn send_empty(req: RequestBuilder, label: &str) -> anyhow::Result<()> {
    send(req, label).await.map(|_| ())
}

// ---------------------------------------------------------------------------
// Secret & config extraction helpers
// ---------------------------------------------------------------------------

pub fn require_token<'a>(secrets: &'a ConnectorSecrets, name: &str) -> anyhow::Result<&'a str> {
    secrets
        .access_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .with_context(|| format!("{name} access token / API key is required"))
}

pub fn opt_token(secrets: &ConnectorSecrets) -> Option<&str> {
    secrets
        .access_token
        .as_deref()
        .or(secrets.bearer_token.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub fn require_secondary<'a>(
    secrets: &'a ConnectorSecrets,
    name: &str,
) -> anyhow::Result<&'a str> {
    secrets
        .secondary_secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .with_context(|| format!("{name} is required"))
}

pub fn require_username<'a>(config: &'a ConnectorConfig, name: &str) -> anyhow::Result<&'a str> {
    config
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .with_context(|| format!("{name} is required"))
}

pub fn base_url_or<'a>(config: &'a ConnectorConfig, default: &'a str) -> String {
    config
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(default)
        .trim_end_matches('/')
        .to_string()
}

pub fn require_base_url(config: &ConnectorConfig, name: &str) -> anyhow::Result<String> {
    let raw = config
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .with_context(|| format!("{name} URL is required"))?;
    let valid = validate_http_url(raw)?;
    Ok(valid.trim_end_matches('/').to_string())
}

pub fn sanitize_tenant_id(raw: &str) -> String {
    let trimmed = raw.trim();
    if !trimmed.is_empty()
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    {
        trimmed.to_string()
    } else {
        "common".to_string()
    }
}

pub fn validate_http_url(raw: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        anyhow::bail!("URL cannot be empty or contain control characters");
    }
    let parsed = Url::parse(trimmed).context("invalid URL")?;
    match parsed.scheme() {
        "https" | "http" => {}
        other => anyhow::bail!("unsupported URL scheme '{other}' (use https:// or http://)"),
    }
    if parsed.host_str().is_none() {
        anyhow::bail!("URL must include a host");
    }
    Ok(parsed.to_string())
}

/// Validates a public URL and rejects loopback, link-local, metadata, and private RFC1918 hosts
/// so untrusted LLM inputs (web_fetch, rss) cannot probe internal networks.
pub fn validate_public_fetch_url(raw: &str) -> anyhow::Result<Url> {
    let normalized = validate_http_url(raw)?;
    let parsed = Url::parse(&normalized)?;
    let host = parsed.host_str().context("URL missing host")?.to_ascii_lowercase();
    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host == "metadata.google.internal"
    {
        anyhow::bail!("private or loopback host '{host}' is not allowed for public fetch");
    }
    if let Ok(ip) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
        if is_private_ip(ip) {
            anyhow::bail!("private or loopback IP '{ip}' is not allowed for public fetch");
        }
    }
    Ok(parsed)
}

fn is_private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, c, _] = v4.octets();
            v4.is_loopback()
                || a == 0
                || a >= 240
                || (a, b, c) == (192, 0, 0)
                || (a == 198 && (b & 0xfe) == 18)
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_unspecified()
                || v4.is_multicast()
                || (a == 100 && (64..=127).contains(&b))
        }
        IpAddr::V6(v6) => {
            let seg0 = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg0 & 0xfe00) == 0xfc00
                || (seg0 & 0xffc0) == 0xfe80
                || v6.to_ipv4_mapped().is_some_and(|v4| is_private_ip(IpAddr::V4(v4)))
                // NAT64 can wrap a private IPv4 address.
                || (v6.segments()[..6] == [0x64, 0xff9b, 0, 0, 0, 0]
                    && is_private_ip(IpAddr::V4(std::net::Ipv4Addr::from(
                        (u32::from(v6.segments()[6]) << 16) | u32::from(v6.segments()[7]),
                    ))))
        }
    }
}

#[cfg(test)]
pub fn extract_host_or_url(raw: &str, default_scheme: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        anyhow::bail!("URL or domain is required");
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        Ok(validate_http_url(trimmed)?.trim_end_matches('/').to_string())
    } else {
        Ok(validate_http_url(&format!("{default_scheme}://{trimmed}"))?
            .trim_end_matches('/')
            .to_string())
    }
}

// ---------------------------------------------------------------------------
// Argument & validation helpers
// ---------------------------------------------------------------------------

pub fn str_arg<'a>(args: &'a Value, key: &str) -> anyhow::Result<&'a str> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .with_context(|| format!("missing required string argument '{key}'"))
}

pub fn str_arg_opt<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(|v| v.as_str())
}

pub fn int_arg(args: &Value, key: &str, default: i64, min: i64, max: i64) -> i64 {
    args.get(key)
        .and_then(|v| v.as_i64())
        .unwrap_or(default)
        .clamp(min, max)
}

pub fn f64_arg(args: &Value, key: &str) -> anyhow::Result<f64> {
    args.get(key)
        .and_then(|v| v.as_f64())
        .with_context(|| format!("missing required numeric argument '{key}'"))
}

pub fn f64_arg_opt(args: &Value, key: &str) -> Option<f64> {
    args.get(key).and_then(|v| v.as_f64())
}

pub fn validate_github_repo(repo: &str) -> anyhow::Result<String> {
    let trimmed = repo.trim();
    let Some((owner, name)) = trimmed.split_once('/') else {
        anyhow::bail!("repo must be in 'owner/name' format");
    };
    if owner.is_empty()
        || name.is_empty()
        || name.contains('/')
        || !owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        || owner == ".."
        || name == ".."
    {
        anyhow::bail!("invalid repository identifier '{trimmed}'");
    }
    Ok(format!("{owner}/{name}"))
}

pub fn validate_path_id(raw: &str) -> anyhow::Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains('?')
        || trimmed.contains('#')
        || trimmed.contains("..")
        || trimmed.chars().any(char::is_control)
    {
        anyhow::bail!("invalid resource identifier");
    }
    Ok(trimmed.to_string())
}

pub fn encode_path_segment(raw: &str) -> String {
    let raw = raw.trim();
    if matches!(raw, "." | "..") {
        // URL parsers resolve even encoded dots. Encoding twice leaves a harmless name.
        return raw.replace('.', "%252E");
    }
    // Form encoding writes a space as '+', which is a literal plus inside a path.
    url::form_urlencoded::byte_serialize(raw.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

pub fn encode_rfc822_base64url(to: &str, subject: &str, body: &str) -> anyhow::Result<String> {
    if to.contains(['\r', '\n']) || subject.contains(['\r', '\n']) {
        anyhow::bail!("email headers must not contain newlines");
    }
    let msg = format!(
        "To: {to}\r\nSubject: {subject}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{body}"
    );
    Ok(URL_SAFE_NO_PAD.encode(msg.as_bytes()))
}

// ---------------------------------------------------------------------------
// Lightweight HTML / XML text helpers (zero extra crates)
// ---------------------------------------------------------------------------

pub fn decode_html_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&#x27;", "'")
        .replace("&#x2F;", "/")
        // Last, so "&amp;lt;" becomes "&lt;" and is not decoded twice.
        .replace("&amp;", "&")
}

pub fn strip_html_tags(input: &str) -> String {
    let mut cleaned = input.to_string();
    // Remove <script>, <style>, and <noscript> blocks crudely (case-insensitive).
    for tag in ["script", "style", "noscript", "svg"] {
        let lower = cleaned.to_ascii_lowercase();
        let open = format!("<{tag}");
        let close = format!("</{tag}>");
        let mut out = String::with_capacity(cleaned.len());
        let mut cursor = 0;
        while let Some(rel_start) = lower[cursor..].find(&open) {
            let start = cursor + rel_start;
            out.push_str(&cleaned[cursor..start]);
            if let Some(rel_end) = lower[start..].find(&close) {
                cursor = start + rel_end + close.len();
            } else {
                cursor = cleaned.len();
                break;
            }
        }
        out.push_str(&cleaned[cursor..]);
        cleaned = out;
    }

    let mut text = String::with_capacity(cleaned.len() / 2);
    let mut in_tag = false;
    let mut last_ws = true;
    for ch in cleaned.chars() {
        match ch {
            '<' => {
                in_tag = true;
                if !last_ws {
                    text.push(' ');
                    last_ws = true;
                }
            }
            '>' => {
                in_tag = false;
            }
            _ if !in_tag => {
                if ch.is_whitespace() {
                    if !last_ws {
                        text.push(' ');
                        last_ws = true;
                    }
                } else {
                    text.push(ch);
                    last_ws = false;
                }
            }
            _ => {}
        }
    }
    decode_html_entities(text.trim())
}

pub fn extract_xml_tag(block: &str, tag: &str) -> Option<String> {
    let open_exact = format!("<{tag}>");
    let open_attr = format!("<{tag} ");
    let close = format!("</{tag}>");
    let start_pos = block
        .find(&open_exact)
        .map(|i| i + open_exact.len())
        .or_else(|| {
            let i = block.find(&open_attr)?;
            let gt = block[i..].find('>')?;
            Some(i + gt + 1)
        })?;
    let end_rel = block[start_pos..].find(&close)?;
    let raw = block[start_pos..start_pos + end_rel].trim();
    let unwrapped = raw
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
        .unwrap_or(raw);
    let decoded = decode_html_entities(unwrapped.trim());
    (!decoded.is_empty()).then_some(decoded)
}

pub fn split_xml_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open_exact = format!("<{tag}>");
    let open_attr = format!("<{tag} ");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut cursor = 0;
    while cursor < xml.len() {
        let next = [
            xml[cursor..].find(&open_exact),
            xml[cursor..].find(&open_attr),
        ]
        .into_iter()
        .flatten()
        .min();
        let Some(rel_start) = next else {
            break;
        };
        let start = cursor + rel_start;
        let Some(rel_end) = xml[start..].find(&close) else {
            break;
        };
        let end = start + rel_end;
        out.push(&xml[start..end + close.len()]);
        cursor = end + close.len();
    }
    out
}

pub fn extract_xml_attr(block: &str, tag: &str, attr: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = block.find(&open)?;
    let tag_end = block[start..].find('>')? + start;
    let header = &block[start..tag_end];
    let key = format!("{attr}=\"");
    let val_start = header.find(&key)? + key.len();
    let val_end = header[val_start..].find('"')? + val_start;
    Some(decode_html_entities(&header[val_start..val_end]))
}
