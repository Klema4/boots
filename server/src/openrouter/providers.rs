//! A key is bound to a single provider at creation. The client never supplies
//! a destination at inference time, and catalog URLs are never trusted.
use crate::{connectors::http, model_settings::valid_model};
use anyhow::{Context, ensure};
use boots_stream::providers::ApiProvider;
use reqwest::{Client, RequestBuilder};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{Arc, LazyLock},
    time::{Duration, Instant},
};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Protocol {
    Chat,
    Messages,
    Responses,
    Google,
}

pub(crate) struct Spec {
    pub id: &'static str,
    pub name: &'static str,
    base: &'static str,
    hint: &'static str,
}

const fn api(id: &'static str, name: &'static str, base: &'static str, hint: &'static str) -> Spec {
    Spec {
        id,
        name,
        base,
        hint,
    }
}

const KEY: &str = "Use an API key from your provider account.";
const CLINE: &str = "Use an existing Cline API key. Cline ends this service on January 15, 2027.";
const CUSTOM: &str = "Enter a public HTTPS base URL including the version, without credentials or a query string. Use a key issued by that host.";

static SPECS: &[Spec] = &[
    api(
        "openrouter",
        "OpenRouter",
        "https://openrouter.ai/api/v1",
        KEY,
    ),
    api(
        "commandcode",
        "Command Code",
        "https://api.commandcode.ai/provider/v1",
        "Use a Command Code Studio API key with API access. The Go plan is excluded.",
    ),
    api(
        "opencode-go",
        "OpenCode Go",
        "https://opencode.ai/inference/go",
        "Use a Console key for your Go workspace. Check balance fallback in OpenCode.",
    ),
    api(
        "opencode",
        "OpenCode Console (Zen)",
        "https://opencode.ai/inference",
        "Use a Console workspace key for pay-as-you-go models.",
    ),
    api(
        "kilo",
        "Kilo Gateway",
        "https://ai-gateway.kilo.ai/api/v1",
        "Use a Kilo personal access token. Billing and linked providers are managed in Kilo.",
    ),
    api(
        "kilo-free",
        "Kilo Free",
        "https://ai-gateway.kilo.ai/api/v1",
        "No key needed. Only :free models are available. Kilo receives your chat and limits requests per server IP.",
    ),
    api(
        "cline-pass",
        "ClinePass",
        "https://api.cline.bot/api/v1",
        CLINE,
    ),
    api(
        "cline",
        "Cline credits",
        "https://api.cline.bot/api/v1",
        CLINE,
    ),
    api(
        "openai",
        "OpenAI",
        "https://api.openai.com/v1",
        "Use an OpenAI Platform API key. For ChatGPT subscriptions use Codex on your computer.",
    ),
    api(
        "anthropic",
        "Anthropic",
        "https://api.anthropic.com/v1",
        "Use a Claude Console API key. For Claude subscriptions use Claude Code on your computer.",
    ),
    api(
        "gemini",
        "Google Gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
        "Use a Gemini API key from Google AI Studio.",
    ),
    api(
        "kimi",
        "Kimi Code",
        "https://api.kimi.ai/coding/v1",
        "Use your international Kimi Code membership key for interactive personal chats only.",
    ),
    api(
        "moonshot",
        "Kimi API Platform",
        "https://api.moonshot.ai/v1",
        "Use an international metered Moonshot API key. For membership use Kimi Code.",
    ),
    api(
        "minimax",
        "MiniMax",
        "https://api.minimax.io/v1",
        "Use an international M Plan key or a metered API key.",
    ),
    api(
        "ollama",
        "Ollama Cloud",
        "https://ollama.com/v1",
        "Use an Ollama API key for hosted models.",
    ),
    api(
        "poe",
        "Poe",
        "https://api.poe.com/v1",
        "Use a Poe API key to spend points from your Poe account.",
    ),
    api(
        "synthetic",
        "Synthetic",
        "https://api.synthetic.new/v1",
        "Use a Synthetic subscription API key.",
    ),
    api(
        "nanogpt",
        "NanoGPT",
        "https://api.nano-gpt.com/api/v1",
        "For Pro, set the key to Subscription only in NanoGPT to prevent balance charges.",
    ),
    api("chutes", "Chutes", "https://llm.chutes.ai/v1", KEY),
    api(
        "featherless",
        "Featherless",
        "https://api.featherless.ai/v1",
        "Use a key from your subscription or metered account.",
    ),
    api(
        "alibaba",
        "Alibaba Cloud Model Studio",
        "https://dashscope-intl.aliyuncs.com/compatible-mode/v1",
        "Use a Singapore-region metered API key.",
    ),
    api(
        "deepinfra",
        "DeepInfra",
        "https://api.deepinfra.com/v1/openai",
        KEY,
    ),
    api(
        "nebius",
        "Nebius Token Factory",
        "https://api.tokenfactory.nebius.com/v1",
        KEY,
    ),
    api(
        "novita",
        "Novita AI",
        "https://api.novita.ai/openai/v1",
        KEY,
    ),
    api(
        "scaleway",
        "Scaleway",
        "https://api.scaleway.ai/v1",
        "Use a key for your default Scaleway project.",
    ),
    api("venice", "Venice", "https://api.venice.ai/api/v1", KEY),
    api("deepseek", "DeepSeek", "https://api.deepseek.com", KEY),
    api("xai", "xAI", "https://api.x.ai/v1", KEY),
    api(
        "mistral",
        "Mistral",
        "https://api.mistral.ai/openai/v1",
        KEY,
    ),
    api(
        "zai",
        "Z.ai",
        "https://api.z.ai/api/paas/v4",
        "Use a metered API key. Coding Plan access is limited to supported products.",
    ),
    api("groq", "Groq", "https://api.groq.com/openai/v1", KEY),
    api("cerebras", "Cerebras", "https://api.cerebras.ai/v1", KEY),
    api(
        "cohere",
        "Cohere",
        "https://api.cohere.ai/compatibility/v1",
        KEY,
    ),
    api("together", "Together AI", "https://api.together.ai/v1", KEY),
    api(
        "fireworks",
        "Fireworks AI",
        "https://api.fireworks.ai/inference/v1",
        KEY,
    ),
    api(
        "huggingface",
        "Hugging Face",
        "https://router.huggingface.co/v1",
        "Use a token with Inference Providers permission.",
    ),
    api(
        "nvidia",
        "NVIDIA NIM",
        "https://integrate.api.nvidia.com/v1",
        KEY,
    ),
    api("sambanova", "SambaNova", "https://api.sambanova.ai/v1", KEY),
    api(
        "siliconflow",
        "SiliconFlow",
        "https://api.siliconflow.com/v1",
        KEY,
    ),
    api(
        "vercel",
        "Vercel AI Gateway",
        "https://ai-gateway.vercel.sh/v1",
        KEY,
    ),
    api(
        "sonar",
        "Perplexity Sonar",
        "https://api.perplexity.ai",
        "Use a Perplexity API key. Boots tools are disabled for Sonar.",
    ),
    api("custom", "Custom · Chat Completions", "", CUSTOM),
    api("custom-responses", "Custom · Responses", "", CUSTOM),
    api("custom-messages", "Custom · Anthropic Messages", "", CUSTOM),
];

pub(crate) fn available() -> Vec<ApiProvider> {
    SPECS
        .iter()
        .filter(|s| s.active())
        .map(|s| ApiProvider {
            id: s.id.into(),
            name: s.name.into(),
            hint: s.hint.into(),
            custom: s.base.is_empty(),
        })
        .collect()
}

fn spec(id: &str) -> anyhow::Result<&'static Spec> {
    SPECS
        .iter()
        .find(|s| s.id == id && s.active())
        .context("Provider unavailable")
}

impl Spec {
    fn active(&self) -> bool {
        !matches!(self.id, "cline" | "cline-pass")
            || chrono::Utc::now().date_naive()
                < chrono::NaiveDate::from_ymd_opt(2027, 1, 15).unwrap()
    }

    fn mixed(&self) -> bool {
        matches!(self.id, "commandcode" | "opencode" | "opencode-go")
    }

    fn protocol(&self) -> Protocol {
        match self.id {
            "anthropic" | "custom-messages" => Protocol::Messages,
            "openai" | "xai" | "custom-responses" => Protocol::Responses,
            _ => Protocol::Chat,
        }
    }
}

// Older OpenRouter keys were encrypted as a single string.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum Credential {
    Legacy(String),
    Account {
        provider: String,
        key: String,
        base: Option<String>,
        tools: bool,
    },
}

impl Credential {
    pub fn new(
        provider: String,
        key: String,
        base: Option<String>,
        tools: bool,
    ) -> anyhow::Result<Self> {
        let spec = spec(&provider)?;
        if spec.id == "kilo-free" {
            ensure!(key.is_empty(), "Anonymous access only");
        } else {
            ensure!(
                (12..=4096).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic()),
                "Invalid key"
            );
        }
        ensure!(spec.base.is_empty() == base.is_some(), "Invalid endpoint");
        let base = base
            .map(|raw| -> anyhow::Result<_> {
                ensure!(raw.len() <= 1024 && !raw.contains(&key), "Invalid URL");
                let url = http::validate_public_fetch_url(&raw)?;
                ensure!(
                    url.scheme() == "https"
                        && url.username().is_empty()
                        && url.password().is_none()
                        && url.query().is_none()
                        && url.fragment().is_none()
                        && url.port_or_known_default() == Some(443),
                    "Use public HTTPS"
                );
                let base = url.as_str().trim_end_matches('/');
                ensure!(
                    !["/chat/completions", "/responses", "/messages", "/models"]
                        .iter()
                        .any(|suffix| base.ends_with(suffix)),
                    "Use the API base"
                );
                Ok(base.to_owned())
            })
            .transpose()?;
        Ok(Self::Account {
            provider,
            key,
            base,
            tools,
        })
    }

    pub fn connect(self, provider: &str, session: Uuid) -> anyhow::Result<Account> {
        let spec = spec(provider)?;
        let (key, base, tools) = match self {
            Self::Legacy(key) if provider == "openrouter" => (key, None, true),
            Self::Account {
                provider: id,
                key,
                base,
                tools,
            } if id == provider => (key, base, tools),
            _ => anyhow::bail!("Incorrect credential type"),
        };
        ensure!(
            key.is_empty() == (provider == "kilo-free")
                && key.bytes().all(|b| b.is_ascii_graphic()),
            "Invalid credential"
        );
        Ok(Account {
            spec,
            key,
            base,
            session,
            tools: tools && provider != "sonar",
            protocol: spec.protocol(),
        })
    }
}

pub struct Account {
    pub(crate) spec: &'static Spec,
    key: String,
    base: Option<String>,
    session: Uuid,
    pub(crate) tools: bool,
    pub(super) protocol: Protocol,
}

type Catalog = BTreeMap<String, Protocol>;

impl Account {
    fn base(&self) -> &str {
        self.base.as_deref().unwrap_or(self.spec.base)
    }

    pub(crate) fn client(&self) -> Client {
        http::provider_client(self.base.is_some())
    }

    pub(crate) async fn select(&mut self, model: &str) -> anyhow::Result<()> {
        if self.spec.mixed() {
            self.protocol = *public_catalog(self.spec)
                .await?
                .get(model)
                .context("Unsupported model")?;
        }
        if self.spec.id == "kilo-free" {
            ensure!(
                model.ends_with(":free"),
                "Only free Kilo models are available"
            );
        }
        if matches!(self.spec.id, "cline-pass" | "cline") {
            ensure!(
                model.starts_with("cline-pass/") == (self.spec.id == "cline-pass"),
                "Wrong Cline billing route"
            );
        }
        Ok(())
    }

    fn key_header(&self) -> reqwest::header::HeaderValue {
        let mut value = reqwest::header::HeaderValue::from_bytes(self.key.as_bytes())
            .expect("key bytes validated on entry");
        value.set_sensitive(true);
        value
    }

    fn auth(&self, req: RequestBuilder) -> RequestBuilder {
        if self.spec.id == "kilo-free" {
            req
        } else if matches!(self.spec.id, "anthropic" | "custom-messages") {
            req.header("x-api-key", self.key_header())
                .header("anthropic-version", "2023-06-01")
        } else {
            req.bearer_auth(&self.key)
        }
    }

    pub(super) fn url(&self, model: &str) -> String {
        let prefix = if matches!(self.spec.id, "opencode" | "opencode-go") {
            match self.protocol {
                Protocol::Messages => "/anthropic/v1",
                Protocol::Google => "/google/v1beta",
                _ => "/openai/v1",
            }
        } else {
            ""
        };
        let suffix = match self.protocol {
            Protocol::Chat => "/chat/completions",
            Protocol::Messages => "/messages",
            Protocol::Responses => "/responses",
            Protocol::Google => {
                return format!(
                    "{}{prefix}/models/{model}:streamGenerateContent?alt=sse",
                    self.base()
                );
            }
        };
        format!("{}{prefix}{suffix}", self.base())
    }

    pub(super) fn request(&self, req: RequestBuilder) -> RequestBuilder {
        let mut req = self.auth(req);
        if self.protocol == Protocol::Messages && self.spec.mixed() {
            req = req.header("anthropic-version", "2023-06-01");
        }
        match self.spec.id {
            "commandcode" => req.header("CommandCode-Session-Id", self.session.to_string()),
            "opencode" | "opencode-go" => {
                req.header("x-opencode-session", self.session.to_string())
            }
            "cline" | "cline-pass" => req.header("X-Response-Format", "openai"),
            "openrouter" => super::boots_headers(req),
            _ => req,
        }
    }

    pub(crate) async fn models(&self) -> anyhow::Result<Vec<String>> {
        let catalog = match self.spec.id {
            "openrouter" => return Ok(super::model_catalog().await?.as_ref().clone()),
            "cline-pass" => {
                return Ok(CLINE_PASS
                    .iter()
                    .map(|m| format!("cline-pass/{m}"))
                    .collect());
            }
            "sonar" => {
                return Ok([
                    "sonar",
                    "sonar-pro",
                    "sonar-reasoning-pro",
                    "sonar-deep-research",
                ]
                .map(String::from)
                .to_vec());
            }
            _ if self.spec.mixed() => {
                return Ok(public_catalog(self.spec).await?.keys().cloned().collect());
            }
            _ => {
                let url = match self.spec.id {
                    "mistral" => "https://api.mistral.ai/v1/models".to_owned(),
                    "cohere" => "https://api.cohere.ai/v1/models?endpoint=chat".to_owned(),
                    "gemini" => {
                        "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1000"
                            .to_owned()
                    }
                    _ => format!("{}/models", self.base()),
                };
                let req = self.client().get(url);
                let req = if self.spec.id == "gemini" {
                    req.header("x-goog-api-key", self.key_header())
                } else {
                    self.auth(req)
                };
                fetch(self.spec, req).await?
            }
        };
        Ok(catalog
            .into_keys()
            .filter(|id| self.key.is_empty() || !id.contains(&self.key))
            .collect())
    }
}

// The public /models route lists metered slugs only. Use the separate
// subscription list published at docs.cline.bot/getting-started/clinepass.
const CLINE_PASS: &[&str] = &[
    "deepseek-v4.1-flash-1017",
    "deepseek-v4.1-flash",
    "deepseek-v4-pro",
    "glm-5.3-flash",
    "glm-5.3",
    "kimi-k3.1-pro",
    "kimi-k3",
    "muse-spark-1.3-contributor",
    "minimax-m3.1-flash",
    "minimax-m3",
    "mimo-v2.6-pro",
    "mimo-v2.6-flash",
    "qwen3.7-max",
    "qwen3.7-plus",
    "qwen3.8-max",
];

/// Only anonymous, multi-protocol catalogs are cached across accounts.
async fn public_catalog(spec: &'static Spec) -> anyhow::Result<Arc<Catalog>> {
    type Cache = BTreeMap<&'static str, (Instant, Arc<Catalog>)>;
    static CACHE: LazyLock<std::sync::Mutex<Cache>> = LazyLock::new(Default::default);
    ensure!(spec.mixed(), "Not a public catalog");
    if let Some((at, models)) = CACHE.lock().unwrap().get(spec.id)
        && at.elapsed() < Duration::from_secs(600)
    {
        return Ok(models.clone());
    }
    let path = if spec.id == "commandcode" {
        "/models"
    } else {
        "/v1/models"
    };
    let models = Arc::new(
        fetch(
            spec,
            http::provider_client(false).get(format!("{}{path}", spec.base)),
        )
        .await?,
    );
    ensure!(!models.is_empty(), "No chat models");
    CACHE
        .lock()
        .unwrap()
        .insert(spec.id, (Instant::now(), models.clone()));
    Ok(models)
}

async fn fetch(spec: &Spec, request: RequestBuilder) -> anyhow::Result<Catalog> {
    let resp = request
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .map_err(reqwest::Error::without_url)?;
    ensure!(
        resp.status().is_success(),
        "Model listing failed ({})",
        resp.status()
    );
    let data: Value = serde_json::from_slice(&http::read_limited(resp, "models").await?)?;
    parse(spec, &data)
}

fn parse(spec: &Spec, data: &Value) -> anyhow::Result<Catalog> {
    let rows = data["data"]
        .as_array()
        .or_else(|| data["models"].as_array())
        .or_else(|| data.as_array())
        .context("Invalid catalog")?;
    let mut models = Catalog::new();
    for row in rows.iter().take(5000) {
        let Some(id) = row["id"]
            .as_str()
            .or_else(|| row["name"].as_str())
            .or_else(|| row.as_str())
        else {
            continue;
        };
        let id = if spec.id == "gemini" {
            id.trim_start_matches("models/")
        } else {
            id
        };
        if !valid_model(id)
            || (spec.id == "kilo-free" && !id.ends_with(":free"))
            || id.ends_with(":batch")
            || id.starts_with("cline-pass/")
        {
            continue;
        }
        let protocol = match spec.id {
            "commandcode" => {
                let Some(routes) = row["supported_endpoints"].as_array() else {
                    continue;
                };
                if routes.iter().any(|r| r == "/chat/completions") {
                    Protocol::Chat
                } else if routes.iter().any(|r| r == "/messages") {
                    Protocol::Messages
                } else if routes.iter().any(|r| r == "/responses") {
                    Protocol::Responses
                } else {
                    continue;
                }
            }
            "opencode" | "opencode-go" => {
                if row["type"] != "chat" {
                    continue;
                }
                let api = &row["api"];
                if api["chat-completions"].is_object() {
                    Protocol::Chat
                } else if api["messages"].is_object() {
                    Protocol::Messages
                } else if api["responses"].is_object() {
                    Protocol::Responses
                } else if api["generate-content"].is_object() && !id.contains('/') {
                    Protocol::Google
                } else {
                    continue;
                }
            }
            _ => {
                let part = id.rsplit('/').next().unwrap_or(id).to_ascii_lowercase();
                if (spec.id == "vercel" && row["type"] != "language")
                    || row["metadata"]["tags"]
                        .as_array()
                        .is_some_and(|tags| tags.iter().any(|t| t == "embed" || t == "rerank"))
                    || row["output_modalities"]
                        .as_array()
                        .is_some_and(|outputs| !outputs.iter().any(|v| v == "text"))
                    || row["supportedGenerationMethods"]
                        .as_array()
                        .is_some_and(|methods| !methods.iter().any(|m| m == "generateContent"))
                    || [
                        "embed",
                        "whisper",
                        "tts-",
                        "moderation",
                        "rerank",
                        "dall-e",
                        "-image",
                        "-audio",
                        "realtime",
                        "transcribe",
                        "-live-",
                        "-video",
                        "-vision-preview",
                    ]
                    .iter()
                    .any(|x| part.contains(x))
                    || row["active"] == false
                    || row["capabilities"]["completion_chat"] == false
                    || row["architecture"]["output_modalities"]
                        .as_array()
                        .is_some_and(|outputs| !outputs.iter().any(|v| v == "text"))
                    || row["type"].as_str().is_some_and(|t| {
                        matches!(
                            t,
                            "embedding" | "image" | "audio" | "video" | "reranker" | "moderation"
                        )
                    })
                {
                    continue;
                }
                spec.protocol()
            }
        };
        models.insert(id.into(), protocol);
    }
    Ok(models)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TOKEN: &str = "example-test-only-value";
    fn account(id: &str) -> Account {
        Credential::new(id.into(), TOKEN.into(), None, true)
            .unwrap()
            .connect(id, Uuid::nil())
            .unwrap()
    }

    #[tokio::test]
    async fn anonymous_access_cannot_use_keyed_or_paid_routes() -> anyhow::Result<()> {
        assert!(Credential::new("kilo".into(), String::new(), None, false).is_err());
        assert!(Credential::new("kilo-free".into(), TOKEN.into(), None, false).is_err());
        let mut a = Credential::new("kilo-free".into(), String::new(), None, false)?
            .connect("kilo-free", Uuid::nil())?;
        let rows = json!({"data":[{"id":"paid"},{"id":"a:free"}]});
        assert_eq!(
            parse(a.spec, &rows)?.into_keys().collect::<Vec<_>>(),
            ["a:free"]
        );
        assert!(a.select("paid").await.is_err());
        a.select("a:free").await?;
        let request = a.request(a.client().post(a.url("a:free"))).build()?;
        assert!(!request.headers().contains_key("authorization"));
        assert!(!request.headers().contains_key("x-api-key"));
        Ok(())
    }

    #[test]
    fn credentials_are_bound_to_one_protocol_and_destination() {
        for s in SPECS.iter().filter(|s| s.active() && s.id != "kilo-free") {
            let custom = s
                .base
                .is_empty()
                .then(|| "https://api.example.org/v1".to_owned());
            let credential = Credential::new(s.id.into(), TOKEN.into(), custom, true).unwrap();
            let account = credential.connect(s.id, Uuid::nil()).unwrap();
            let request = account
                .request(account.client().post(account.url("text")))
                .build()
                .unwrap();
            assert_eq!(request.url().scheme(), "https");
            assert!(!request.url().as_str().contains(TOKEN));
            assert_eq!(
                request.headers().contains_key("x-api-key"),
                account.protocol == Protocol::Messages
            );
            assert_eq!(
                request.headers().contains_key("authorization"),
                account.protocol != Protocol::Messages
            );
        }
        let legacy: Credential = serde_json::from_value(json!(TOKEN)).unwrap();
        assert_eq!(
            legacy.connect("openrouter", Uuid::nil()).unwrap().key,
            TOKEN
        );
        assert!(
            Credential::Legacy(TOKEN.into())
                .connect("kilo", Uuid::nil())
                .is_err()
        );
        assert!(Credential::new("unknown".into(), TOKEN.into(), None, true).is_err());
        assert!(
            Credential::new(
                "kilo".into(),
                TOKEN.into(),
                Some("https://example.com".into()),
                true
            )
            .is_err()
        );
        for url in [
            "https://localhost",
            "https://[::1]",
            "https://10.0.0.1",
            "http://example.org",
            "https://secret@example.org",
            "https://example.org/?key=xx",
            "https://example.org/v1/chat/completions",
            "https://example.org:8080",
            "https://[::ffff:127.0.0.1]/v1",
        ] {
            assert!(
                Credential::new("custom".into(), TOKEN.into(), Some(url.into()), true).is_err()
            );
        }
    }

    #[test]
    fn session_headers_and_model_protocols_are_provider_specific() -> anyhow::Result<()> {
        for (id, header) in [
            ("commandcode", "commandcode-session-id"),
            ("opencode", "x-opencode-session"),
            ("opencode-go", "x-opencode-session"),
        ] {
            let mut a = account(id);
            let session = Uuid::now_v7();
            a.session = session;
            for protocol in [Protocol::Chat, Protocol::Messages, Protocol::Responses] {
                a.protocol = protocol;
                let req = a.request(a.client().post(a.url("test"))).build()?;
                assert_eq!(req.headers()[header], session.to_string());
                assert_eq!(req.url().path().contains("/go/"), id == "opencode-go");
                assert_eq!(req.headers()["authorization"], format!("Bearer {TOKEN}"));
            }
        }
        let cmd = parse(
            spec("commandcode")?,
            &json!({"data":[
            {"id":"claude","supported_endpoints":["/messages"]},
            {"id":"model","supported_endpoints":["/chat/completions","/responses"]},
            {"id":"not-chat","supported_endpoints":["/systemone"]}]}),
        )?;
        assert_eq!(
            cmd,
            BTreeMap::from([
                ("claude".into(), Protocol::Messages),
                ("model".into(), Protocol::Chat)
            ])
        );
        let oc = parse(
            spec("opencode-go")?,
            &json!({"data":[
            {"id":"test","type":"chat","api":{"responses":{"base_url":"https://untrusted"}}},
            {"id":"g","type":"chat","api":{"generate-content":{}}},
            {"id":"hidden","type":"decision","api":{"responses":{}}}]}),
        )?;
        assert_eq!(oc["test"], Protocol::Responses);
        assert_eq!(oc["g"], Protocol::Google);
        assert_eq!(oc.len(), 2);
        let mut a = account("opencode-go");
        a.protocol = oc["test"];
        assert_eq!(
            a.url("test"),
            "https://opencode.ai/inference/go/openai/v1/responses"
        );
        assert_eq!(
            account("kilo").url("test"),
            "https://ai-gateway.kilo.ai/api/v1/chat/completions"
        );
        Ok(())
    }

    #[tokio::test]
    async fn pass_and_credits_never_substitute_for_each_other() -> anyhow::Result<()> {
        if spec("cline-pass").is_err() {
            assert!(spec("cline").is_err());
            return Ok(());
        }
        let mut pass = account("cline-pass");
        let models = pass.models().await?;
        assert!(models.iter().all(|m| m.starts_with("cline-pass/")));
        assert!(pass.select("openai/gpt").await.is_err());
        assert!(account("cline").select(&models[0]).await.is_err());
        assert_eq!(
            pass.request(pass.client().post(pass.url(&models[0])))
                .build()?
                .headers()["x-response-format"],
            "openai"
        );
        Ok(())
    }

    #[tokio::test]
    #[ignore = "read public provider catalogs without credentials or inference"]
    async fn public_provider_catalogs() -> anyhow::Result<()> {
        let router = super::super::model_catalog().await?;
        ensure!(!router.is_empty(), "Empty OpenRouter catalog");
        println!("openrouter: {} models", router.len());
        for id in [
            "commandcode",
            "opencode-go",
            "opencode",
            "kilo",
            "cline",
            "poe",
            "nanogpt",
            "synthetic",
            "chutes",
            "featherless",
            "deepinfra",
            "novita",
            "venice",
            "ollama",
            "huggingface",
            "nvidia",
            "sambanova",
            "vercel",
        ] {
            let Ok(s) = spec(id) else { continue };
            let models = if s.mixed() {
                public_catalog(s).await?.as_ref().clone()
            } else {
                fetch(
                    s,
                    http::provider_client(false).get(format!("{}/models", s.base)),
                )
                .await?
            };
            println!("{id}: {} chat models", models.len());
            ensure!(!models.is_empty(), "Empty {id} catalog");
            if s.mixed() {
                let mut a = account(id);
                for (id, expected) in &models {
                    a.select(id).await?;
                    assert_eq!(&a.protocol, expected);
                }
            }
        }
        Ok(())
    }
}
