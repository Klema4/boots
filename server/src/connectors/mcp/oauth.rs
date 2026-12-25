//! Sign-in for remote MCP servers: finds the authorization server from the MCP URL, registers
//! Boots as a client and uses the authorization code flow with PKCE. Users need no developer
//! account or client secret.

use anyhow::{Context, bail, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::{Host, Url};

use crate::connectors::http::{public_client, send_json};
use crate::connectors::oauth::{ClientAuth, OAuthTokenResult, request_token};

/// Everything needed to exchange a code now and refresh the token later.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct McpOAuth {
    pub token_endpoint: String,
    pub client_auth: ClientAuth,
    pub resource: String,
}

/// Kept encrypted between the start of a sign-in and its callback.
#[derive(Debug, Serialize, Deserialize)]
pub struct PendingSignIn {
    pub oauth: McpOAuth,
    pub client_id: String,
    pub client_secret: Option<String>,
    pub verifier: String,
}

#[derive(Debug)]
struct Discovered {
    resource: String,
    scope: Option<String>,
    authorize: Url,
    token: Url,
    register: Option<Url>,
    /// Methods the server accepts at its token endpoint.
    methods: Vec<String>,
}

pub fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(name)) => name == "localhost" || name.ends_with(".localhost"),
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// Returns the URL to open in a browser and the data the callback will need.
pub async fn start(
    client: &Client,
    mcp_url: &str,
    redirect_uri: &str,
    state: &str,
) -> anyhow::Result<(String, PendingSignIn)> {
    let found = discover(client, mcp_url).await?;
    let register = found
        .register
        .clone()
        .context("this server does not support automatic sign-in. Paste an access token instead")?;
    let supported = |name: &str| found.methods.iter().any(|m| m == name);
    let wanted = if supported("none") {
        ClientAuth::None
    } else if supported("client_secret_post") {
        ClientAuth::Post
    } else {
        ClientAuth::Basic
    };
    let request = fetcher(client, mcp_url, &register).post(register).json(&json!({
        "client_name": "Boots",
        "redirect_uris": [redirect_uri],
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": wanted.name(),
    }));
    let client_info = send_json(request, "Client registration").await?;
    let text = |key: &str| client_info.get(key).and_then(Value::as_str).map(str::to_owned);
    let client_id = text("client_id").context("the server did not return a client ID")?;
    let client_secret = text("client_secret").filter(|s| !s.is_empty());
    // A server may assign a different method than the one requested.
    let client_auth = match (text("token_endpoint_auth_method").as_deref(), &client_secret) {
        (_, None) => ClientAuth::None,
        (Some("client_secret_basic"), _) => ClientAuth::Basic,
        (Some("client_secret_post"), _) => ClientAuth::Post,
        (Some("none"), _) => ClientAuth::None,
        _ => wanted,
    };

    let verifier = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
    let digest = ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes());
    let mut url = found.authorize;
    {
        let mut query = url.query_pairs_mut();
        query
            .append_pair("response_type", "code")
            .append_pair("client_id", &client_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("state", state)
            .append_pair("code_challenge", &URL_SAFE_NO_PAD.encode(digest))
            .append_pair("code_challenge_method", "S256")
            .append_pair("resource", &found.resource);
        if let Some(scope) = &found.scope {
            query.append_pair("scope", scope);
        }
    }
    let pending = PendingSignIn {
        oauth: McpOAuth {
            token_endpoint: found.token.into(),
            client_auth,
            resource: found.resource,
        },
        client_id,
        client_secret,
        verifier,
    };
    Ok((url.into(), pending))
}

impl McpOAuth {
    pub async fn exchange(
        &self,
        client: &Client,
        mcp_url: &str,
        pending: &PendingSignIn,
        redirect_uri: &str,
        code: &str,
    ) -> anyhow::Result<OAuthTokenResult> {
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", &pending.verifier),
            ("resource", &self.resource),
        ];
        let id = (pending.client_id.as_str(), pending.client_secret.as_deref());
        self.token(client, mcp_url, id, &form).await
    }

    pub async fn refresh(
        &self,
        client: &Client,
        mcp_url: &str,
        id: (&str, Option<&str>),
        refresh_token: &str,
    ) -> anyhow::Result<OAuthTokenResult> {
        let form = [
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("resource", &self.resource),
        ];
        self.token(client, mcp_url, id, &form).await
    }

    async fn token(
        &self,
        client: &Client,
        mcp_url: &str,
        (id, secret): (&str, Option<&str>),
        form: &[(&str, &str)],
    ) -> anyhow::Result<OAuthTokenResult> {
        let endpoint = Url::parse(&self.token_endpoint)?;
        let request = fetcher(client, mcp_url, &endpoint).post(endpoint);
        request_token(request, self.client_auth, id, secret, form, "MCP sign-in").await
    }
}

/// The user chose the MCP server, so it may be on the local network. The URLs it sends us are
/// not trusted the same way and must be public unless they stay on that server.
fn fetcher<'a>(client: &'a Client, mcp_url: &str, target: &Url) -> &'a Client {
    let same_host = Url::parse(mcp_url).is_ok_and(|u| u.host() == target.host());
    if same_host { client } else { public_client() }
}

/// Credentials pass through these URLs, so plain HTTP is only fine on the server's own host.
fn endpoint(raw: &str, mcp: &Url) -> anyhow::Result<Url> {
    let url = Url::parse(raw).context("the server returned an invalid sign-in URL")?;
    let safe = url.scheme() == "https" || (url.scheme() == "http" && url.host() == mcp.host());
    ensure!(safe, "the server returned an insecure sign-in URL");
    Ok(url)
}

/// `https://host/a/b` with suffix `x` becomes `https://host/.well-known/x/a/b`.
fn well_known(base: &Url, suffix: &str, with_path: bool) -> Url {
    let path = base.path().trim_end_matches('/');
    let mut url = base.clone();
    url.set_query(None);
    url.set_fragment(None);
    url.set_path(&format!("/.well-known/{suffix}{}", if with_path { path } else { "" }));
    url
}

async fn metadata(client: &Client, mcp_url: &str, url: Url, key: &str) -> Option<Value> {
    let request = fetcher(client, mcp_url, &url).get(url).header("Accept", "application/json");
    let value = send_json(request, "Sign-in metadata").await.ok()?;
    value.get(key).is_some().then_some(value)
}

/// First answer in order of preference. All candidates are asked at once.
async fn first_metadata(
    client: &Client,
    mcp_url: &str,
    mut candidates: Vec<Url>,
    key: &str,
) -> Option<Value> {
    candidates.dedup();
    let requests = candidates.into_iter().map(|url| metadata(client, mcp_url, url, key));
    futures::future::join_all(requests).await.into_iter().flatten().next()
}

async fn discover(client: &Client, mcp_url: &str) -> anyhow::Result<Discovered> {
    let mcp = Url::parse(mcp_url)?;
    let probe = client
        .post(mcp.clone())
        .header("Accept", "application/json, text/event-stream")
        .json(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "protocolVersion": super::MCP_PROTOCOL_VERSION, "capabilities": {},
                "clientInfo": { "name": "boots", "version": env!("CARGO_PKG_VERSION") }
            }
        }))
        .send()
        .await
        .map_err(reqwest::Error::without_url)
        .context("reach MCP server")?;
    let challenge = (probe.status() == StatusCode::UNAUTHORIZED)
        .then(|| probe.headers().get_all("www-authenticate"))
        .into_iter()
        .flatten()
        .filter_map(|v| v.to_str().ok())
        .collect::<Vec<_>>()
        .join(", ");

    let resource_name = "oauth-protected-resource";
    let hinted = match challenge_value(&challenge, "resource_metadata") {
        Some(raw) => {
            let url = endpoint(&raw, &mcp)?;
            metadata(client, mcp_url, url, "authorization_servers").await
        }
        None => None,
    };
    let resource = match hinted {
        Some(found) => Some(found),
        None => {
            let guesses = [true, false].map(|p| well_known(&mcp, resource_name, p)).to_vec();
            first_metadata(client, mcp_url, guesses, "authorization_servers").await
        }
    };
    let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(str::to_owned);
    let list = |v: &Value, key: &str| -> Vec<String> {
        let items = v.get(key).and_then(Value::as_array).into_iter().flatten();
        items.filter_map(|i| i.as_str().map(str::to_owned)).collect()
    };

    // Older servers publish only the authorization metadata, on the MCP host itself.
    let issuer = match resource.as_ref().and_then(|r| list(r, "authorization_servers").into_iter().next()) {
        Some(raw) => endpoint(&raw, &mcp)?,
        None => mcp.join("/")?,
    };
    let openid = "openid-configuration";
    let mut appended = issuer.clone();
    appended.set_path(&format!("{}/.well-known/{openid}", issuer.path().trim_end_matches('/')));
    let candidates = vec![
        well_known(&issuer, "oauth-authorization-server", true),
        well_known(&issuer, openid, true),
        appended,
        well_known(&issuer, "oauth-authorization-server", false),
    ];
    let server = first_metadata(client, mcp_url, candidates, "authorization_endpoint")
        .await
        .context("this server does not offer sign-in. Paste an access token if it needs one")?;

    let challenges = list(&server, "code_challenge_methods_supported");
    if !challenges.is_empty() && !challenges.iter().any(|m| m == "S256") {
        bail!("the sign-in server does not support PKCE");
    }
    let scopes = resource.as_ref().map(|r| list(r, "scopes_supported")).unwrap_or_default();
    let required = |key: &str| -> anyhow::Result<Url> {
        endpoint(&text(&server, key).with_context(|| format!("missing {key}"))?, &mcp)
    };
    let mut methods = list(&server, "token_endpoint_auth_methods_supported");
    if methods.is_empty() {
        methods.push("client_secret_basic".into()); // The default in RFC 8414.
    }
    Ok(Discovered {
        // The identifier must be the one the server uses for itself.
        resource: resource.as_ref().and_then(|r| text(r, "resource")).unwrap_or_else(|| mcp.to_string()),
        scope: challenge_value(&challenge, "scope")
            .or_else(|| (!scopes.is_empty()).then(|| scopes.join(" "))),
        authorize: required("authorization_endpoint")?,
        token: required("token_endpoint")?,
        register: text(&server, "registration_endpoint")
            .map(|raw| endpoint(&raw, &mcp))
            .transpose()?,
        methods,
    })
}

/// Reads `key="value"` from a `WWW-Authenticate` header.
fn challenge_value(header: &str, key: &str) -> Option<String> {
    let start = header.find(&format!("{key}="))? + key.len() + 1;
    let rest = &header[start..];
    let value = match rest.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next()?,
        None => rest.split([',', ' ']).next()?,
    };
    (!value.is_empty()).then(|| value.to_owned())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[test]
    fn metadata_urls_follow_the_specification() {
        let base = Url::parse("https://a.example/mcp/v1?x=1").unwrap();
        assert_eq!(
            well_known(&base, "oauth-protected-resource", true).as_str(),
            "https://a.example/.well-known/oauth-protected-resource/mcp/v1"
        );
        assert_eq!(
            well_known(&base, "oauth-protected-resource", false).as_str(),
            "https://a.example/.well-known/oauth-protected-resource"
        );
        let header = r#"Bearer error="invalid_token", resource_metadata="https://a.example/m", scope=read"#;
        assert_eq!(challenge_value(header, "resource_metadata").unwrap(), "https://a.example/m");
        assert_eq!(challenge_value(header, "scope").unwrap(), "read");
        assert_eq!(challenge_value(header, "missing"), None);
    }

    #[test]
    fn a_server_cannot_send_credentials_to_an_insecure_url() {
        let public = Url::parse("https://mcp.example/").unwrap();
        let local = Url::parse("http://192.168.1.5:9000/mcp").unwrap();
        assert!(endpoint("https://auth.example/token", &public).is_ok());
        assert!(endpoint("http://auth.example/token", &public).is_err());
        assert!(endpoint("http://192.168.1.5:9000/token", &local).is_ok());
        assert!(endpoint("javascript:alert(1)", &public).is_err());
    }

    /// Reads public metadata only. It registers nothing.
    #[tokio::test]
    #[ignore = "needs internet access"]
    async fn live_oauth_presets_support_automatic_sign_in() {
        let client = crate::connectors::http::http_client();
        let presets = crate::connectors::mcp_presets();
        let runs = presets.iter().filter(|p| p.auth_mode == "oauth").map(|p| {
            let client = client.clone();
            async move {
                match discover(&client, &p.url).await {
                    Ok(d) if d.register.is_some() => None,
                    Ok(_) => Some(format!("{}: no registration", p.id)),
                    Err(e) => Some(format!("{}: {e:#}", p.id)),
                }
            }
        });
        let results = futures::future::join_all(runs).await;
        println!("checked {}", results.len());
        let failed: Vec<_> = results.into_iter().flatten().collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
