use crate::{BootsClient, PairingCompleteResponse};
use serde::Deserialize;
use std::net::IpAddr;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerProbe {
    pub url: String,
    pub version: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthError {
    pub summary: String,
    pub hint: Option<String>,
    pub detail: String,
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.summary)
    }
}

impl std::error::Error for AuthError {}

fn is_local_or_ip(host: &str) -> bool {
    let bare = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    if bare == "localhost" || bare.ends_with(".localhost") || bare.ends_with(".local") {
        return true;
    }
    bare.parse::<IpAddr>().is_ok()
}

fn extract_host_candidate(raw: &str) -> &str {
    let authority = raw.split('/').next().unwrap_or(raw);
    if authority.starts_with('[') {
        authority
            .find(']')
            .map(|end| &authority[..=end])
            .unwrap_or(authority)
    } else {
        authority.split(':').next().unwrap_or(authority)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeReport {
    pub probe: ServerProbe,
    /// `(url, error_detail)` for each attempted URL in order (`None` means succeeded).
    pub attempts: Vec<(String, Option<String>)>,
}

fn validate_parsed_url(candidate: &str) -> Result<String, String> {
    let parsed = reqwest::Url::parse(candidate).map_err(|_| {
        "Invalid server address. Example: https://boots.example.com or 10.0.0.5:8080".to_string()
    })?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Use http:// or https:// for the server address.".into());
    }
    if parsed.host_str().is_none() {
        return Err("Enter a valid hostname or IP address.".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Do not include credentials in the server address.".into());
    }
    Ok(parsed.as_str().trim_end_matches('/').to_string())
}

/// Build the ordered list of URLs to try for a user-entered server address.
///
/// If a scheme (`http://` or `https://`) is specified, only that URL is returned.
/// If no scheme is given, `https://` is tried first, then `http://` as fallback.
pub fn candidate_server_urls(raw: &str) -> Result<Vec<String>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Enter the server address.".into());
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err("Server address cannot contain spaces.".into());
    }
    if trimmed.contains("://") {
        return Ok(vec![validate_parsed_url(trimmed)?]);
    }
    let https = validate_parsed_url(&format!("https://{trimmed}"))?;
    let http = validate_parsed_url(&format!("http://{trimmed}"))?;
    Ok(vec![https, http])
}

/// Normalize a user-entered server address into a valid `http://` or `https://` base URL.
///
/// Bare IP addresses and local hostnames default to `http://`; public domains default to `https://`.
pub fn normalize_server_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Enter the server address.".into());
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err("Server address cannot contain spaces.".into());
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        let host = extract_host_candidate(trimmed);
        let scheme = if is_local_or_ip(host) { "http" } else { "https" };
        format!("{scheme}://{trimmed}")
    };
    validate_parsed_url(&candidate)
}

/// Returns true when the input looks like a hex pairing/invitation code (e.g. from `boots-server pair`).
pub fn looks_like_pairing_code(value: &str) -> bool {
    let trimmed = value.trim();
    (24..=64).contains(&trimmed.len()) && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
}

fn error_chain(err: &dyn std::error::Error) -> String {
    let mut parts = vec![err.to_string()];
    let mut cur = err.source();
    while let Some(src) = cur {
        parts.push(src.to_string());
        cur = src.source();
    }
    parts.join(" | ")
}

pub fn classify_reqwest_error(url: &str, err: &reqwest::Error) -> AuthError {
    let chain = error_chain(err);
    let lower = chain.to_ascii_lowercase();
    if err.is_builder() {
        return AuthError {
            summary: "Invalid server address.".into(),
            hint: Some("Check the address format, e.g. https://boots.example.com or http://10.0.0.5:8080.".into()),
            detail: format!("URL builder error for {url}"),
        };
    }
    if err.is_timeout() || lower.contains("timed out") {
        return AuthError {
            summary: format!("Timed out connecting to {url}."),
            hint: Some("Check that the server is running, reachable on this network, and not blocked by a firewall.".into()),
            detail: format!("timeout contacting {url}"),
        };
    }
    if lower.contains("certificate")
        || lower.contains("unknown issuer")
        || lower.contains("tls")
        || lower.contains("ssl")
        || lower.contains("handshake")
    {
        return AuthError {
            summary: "TLS certificate error.".into(),
            hint: Some(if url.starts_with("https://") {
                "The server's HTTPS certificate could not be verified. For a LAN/IP server without HTTPS, use http://.".into()
            } else {
                "Check the server's HTTPS/TLS configuration.".into()
            }),
            detail: format!("TLS error: {}", err),
        };
    }
    if lower.contains("dns error")
        || lower.contains("failed to lookup")
        || lower.contains("nodename nor servname")
        || lower.contains("name or service not known")
        || lower.contains("no such host")
    {
        return AuthError {
            summary: "Could not resolve server hostname.".into(),
            hint: Some("Check the domain spelling and your DNS / VPN connection.".into()),
            detail: format!("DNS lookup failed for {url}"),
        };
    }
    if lower.contains("connection refused") {
        return AuthError {
            summary: format!("Connection refused at {url}."),
            hint: Some("Boots Server is not listening on that host/port, or Docker port mapping isn't exposed.".into()),
            detail: format!("TCP connection refused at {url}"),
        };
    }
    if lower.contains("network is unreachable") || lower.contains("no route to host") {
        return AuthError {
            summary: format!("Server is unreachable at {url}."),
            hint: Some("Check that you are on the same local network or VPN as the server.".into()),
            detail: format!("network unreachable for {url}"),
        };
    }
    AuthError {
        summary: format!("Could not connect to {url}."),
        hint: Some("Check the server address, port, and network connection.".into()),
        detail: err.to_string(),
    }
}

pub fn classify_http_status(
    endpoint: &str,
    status: reqwest::StatusCode,
    body: &str,
    register: bool,
) -> AuthError {
    let code = status.as_u16();
    let snippet = body.trim();
    let detail = if snippet.is_empty() || snippet.starts_with('<') {
        format!("HTTP {code} {} on {endpoint}", status.canonical_reason().unwrap_or(""))
    } else {
        let short: String = snippet.chars().take(120).collect();
        format!("HTTP {code} on {endpoint}: {short}")
    };
    match code {
        401 => AuthError {
            summary: "Code was rejected (HTTP 401).".into(),
            hint: Some("The code is invalid, expired (15 min limit), or already used. Run boots-server pair for a fresh one.".into()),
            detail,
        },
        403 => AuthError {
            summary: if register {
                "Registration was denied (HTTP 403).".into()
            } else {
                "Access denied (HTTP 403).".into()
            },
            hint: Some(if register {
                "Public registration may be disabled or the server password is wrong. If you have a code from boots-server pair, switch to Connect with code.".into()
            } else {
                "A proxy or Cloudflare rule may be blocking the request, or your account lacks permission.".into()
            }),
            detail,
        },
        404 => AuthError {
            summary: format!("Endpoint not found (HTTP 404) at {endpoint}."),
            hint: Some("Check that the URL points to a Boots Server (not another app on the same port) and that your reverse proxy forwards /v1/.".into()),
            detail,
        },
        429 => AuthError {
            summary: "Too many attempts (HTTP 429).".into(),
            hint: Some("Wait a moment before trying again.".into()),
            detail,
        },
        500..=599 => AuthError {
            summary: format!("Server error (HTTP {code})."),
            hint: Some("Check the Boots server logs (~/boots/boots logs) or reverse proxy upstream.".into()),
            detail,
        },
        _ => AuthError {
            summary: format!("Unexpected response (HTTP {code})."),
            hint: Some("Check the server address and server logs.".into()),
            detail,
        },
    }
}

#[derive(Deserialize)]
struct InfoPayload {
    name: Option<String>,
    version: Option<String>,
}

pub async fn probe_single(url: &str) -> Result<ServerProbe, AuthError> {
    let endpoint = format!("{url}/v1/info");
    let started = Instant::now();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .build()
        .map_err(|e| classify_reqwest_error(url, &e))?;
    let resp = client
        .get(&endpoint)
        .send()
        .await
        .map_err(|e| classify_reqwest_error(url, &e))?;
    let latency_ms = started.elapsed().as_millis() as u64;
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(classify_http_status("/v1/info", status, &text, false));
    }
    let info: InfoPayload = serde_json::from_str(&text).map_err(|_| AuthError {
        summary: format!("Reached {url}, but it isn't a Boots Server."),
        hint: Some("The server returned non-JSON content (possibly another service, login page, or proxy error). Check the port and URL.".into()),
        detail: format!("HTTP 200 on /v1/info with non-JSON body ({} bytes)", text.len()),
    })?;
    if info.name.as_deref() != Some("boots-server") {
        return Err(AuthError {
            summary: format!("Reached {url}, but it did not identify as Boots Server."),
            hint: Some("Verify that the port and reverse proxy point to boots-server.".into()),
            detail: format!("unexpected /v1/info name: {:?}", info.name),
        });
    }
    Ok(ServerProbe {
        url: url.to_string(),
        version: info.version.unwrap_or_else(|| "unknown".into()),
        latency_ms,
    })
}

/// Reach `GET /v1/info` on a server and verify it identifies itself as `boots-server`.
///
/// When no scheme is provided, tries `https://` first and falls back to `http://`.
/// If both fail, returns a combined `AuthError` describing both failures.
pub async fn probe_server(raw_url: &str) -> Result<ProbeReport, AuthError> {
    let candidates = candidate_server_urls(raw_url).map_err(|summary| AuthError {
        summary,
        hint: Some("Example: https://boots.example.com or 10.0.0.5:8080".into()),
        detail: "invalid server address".into(),
    })?;
    let mut attempts = Vec::with_capacity(candidates.len());
    let mut errors = Vec::with_capacity(candidates.len());

    for url in &candidates {
        match probe_single(url).await {
            Ok(probe) => {
                attempts.push((url.clone(), None));
                return Ok(ProbeReport { probe, attempts });
            }
            Err(err) => {
                attempts.push((url.clone(), Some(err.detail.clone())));
                errors.push((url.clone(), err));
            }
        }
    }

    if errors.len() == 1 {
        return Err(errors.remove(0).1);
    }

    let (_, https_err) = &errors[0];
    let (_, http_err) = &errors[1];
    let target = raw_url.trim().trim_end_matches('/');
    let hint = if https_err.detail.contains("DNS lookup failed")
        || http_err.detail.contains("DNS lookup failed")
    {
        "Could not resolve the hostname. Check the spelling and your DNS or VPN."
    } else if https_err.detail.contains("connection refused")
        && http_err.detail.contains("connection refused")
    {
        "Connection was refused on both HTTPS and HTTP. Check that Boots Server is running and that its port is exposed."
    } else {
        "Check that Boots Server is running, the address and port are right, and no firewall or proxy is blocking access."
    };

    Err(AuthError {
        summary: format!("Could not reach {target} over HTTPS or HTTP."),
        hint: Some(hint.into()),
        detail: format!("HTTPS: {} | HTTP: {}", https_err.detail, http_err.detail),
    })
}

impl BootsClient {
    /// Complete pairing or account registration with rich, structured error diagnostics.
    pub async fn authenticate(
        &self,
        code_or_password: &str,
        register: bool,
    ) -> Result<PairingCompleteResponse, AuthError> {
        let code = if register {
            let endpoint = format!("{}/v1/pairing/request", self.base_url);
            let resp = self
                .http
                .post(&endpoint)
                .timeout(Duration::from_secs(10))
                .json(&serde_json::json!({ "password": code_or_password }))
                .send()
                .await
                .map_err(|e| classify_reqwest_error(&self.base_url, &e))?;
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            if !status.is_success() {
                return Err(classify_http_status("/v1/pairing/request", status, &body, true));
            }
            let req: crate::PairingRequestResponse =
                serde_json::from_str(&body).map_err(|_| AuthError {
                    summary: "Server returned an unexpected response during registration.".into(),
                    hint: Some("Check that you are connecting to a compatible Boots Server.".into()),
                    detail: "invalid JSON from /v1/pairing/request".into(),
                })?;
            req.code
        } else {
            code_or_password.trim().to_string()
        };

        let endpoint = format!("{}/v1/pairing/complete", self.base_url);
        let resp = self
            .http
            .post(&endpoint)
            .timeout(Duration::from_secs(10))
            .json(&serde_json::json!({ "code": code }))
            .send()
            .await
            .map_err(|e| classify_reqwest_error(&self.base_url, &e))?;
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(classify_http_status(
                "/v1/pairing/complete",
                status,
                &body,
                false,
            ));
        }
        serde_json::from_str(&body).map_err(|_| AuthError {
            summary: "Server returned an unexpected response while completing pairing.".into(),
            hint: Some("Check that the server is running a compatible version of Boots Server.".into()),
            detail: "invalid JSON from /v1/pairing/complete".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_https_then_http_candidates_when_scheme_omitted() {
        assert_eq!(
            candidate_server_urls("10.69.2.203:8280").unwrap(),
            vec![
                "https://10.69.2.203:8280".to_string(),
                "http://10.69.2.203:8280".to_string()
            ]
        );
        assert_eq!(
            candidate_server_urls("boots.vonturkowitz.cz").unwrap(),
            vec![
                "https://boots.vonturkowitz.cz".to_string(),
                "http://boots.vonturkowitz.cz".to_string()
            ]
        );
        assert_eq!(
            candidate_server_urls("https://boots.vonturkowitz.cz/").unwrap(),
            vec!["https://boots.vonturkowitz.cz".to_string()]
        );
        assert_eq!(
            candidate_server_urls("http://localhost:8280/").unwrap(),
            vec!["http://localhost:8280".to_string()]
        );
        assert!(candidate_server_urls("").is_err());
        assert!(candidate_server_urls("ftp://boots.example.com").is_err());
    }

    #[test]
    fn normalizes_local_ips_and_public_domains() {
        assert_eq!(
            normalize_server_url("10.69.2.203:8280").unwrap(),
            "http://10.69.2.203:8280"
        );
        assert_eq!(
            normalize_server_url("  http://localhost:8280/  ").unwrap(),
            "http://localhost:8280"
        );
        assert_eq!(
            normalize_server_url("localhost:8080").unwrap(),
            "http://localhost:8080"
        );
        assert_eq!(
            normalize_server_url("raspberrypi.local:8080").unwrap(),
            "http://raspberrypi.local:8080"
        );
        assert_eq!(
            normalize_server_url("[::1]:8080").unwrap(),
            "http://[::1]:8080"
        );
        assert_eq!(
            normalize_server_url("boots.vonturkowitz.cz").unwrap(),
            "https://boots.vonturkowitz.cz"
        );
        assert_eq!(
            normalize_server_url("https://boots.adam-klement.cz/").unwrap(),
            "https://boots.adam-klement.cz"
        );
        assert!(normalize_server_url("").is_err());
        assert!(normalize_server_url("http://has space.example").is_err());
        assert!(normalize_server_url("ftp://boots.example.com").is_err());
        assert!(normalize_server_url("https://user:pass@boots.example.com").is_err());
    }

    #[test]
    fn detects_hex_pairing_codes() {
        assert!(looks_like_pairing_code("E88E9C19761CF56936E4BFED5CF8BB75"));
        assert!(looks_like_pairing_code("  e88e9c19761cf56936e4bfed5cf8bb75  "));
        assert!(!looks_like_pairing_code(""));
        assert!(!looks_like_pairing_code("my-secret-password"));
        assert!(!looks_like_pairing_code("deadbeef"));
    }

    #[test]
    fn classifies_common_http_auth_statuses() {
        let e401 = classify_http_status("/v1/pairing/complete", reqwest::StatusCode::UNAUTHORIZED, "", false);
        assert!(e401.summary.contains("401"));
        assert!(e401.hint.unwrap().contains("boots-server pair"));

        let e403_reg = classify_http_status("/v1/pairing/request", reqwest::StatusCode::FORBIDDEN, "", true);
        assert!(e403_reg.summary.contains("403"));
        assert!(e403_reg.hint.unwrap().contains("Connect with code"));

        let e404 = classify_http_status("/v1/info", reqwest::StatusCode::NOT_FOUND, "<html>404</html>", false);
        assert!(e404.summary.contains("404"));
        assert!(!e404.detail.contains("<html>"));
    }
}
