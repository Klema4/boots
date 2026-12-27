use super::BootsClient;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub struct Host {
    pub owner: String,
    pub hostname: Option<String>,
    pub missing: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize)]
pub struct Setup {
    pub active: u32,
    pub idle: u32,
    pub stopping: u32,
    pub queued: u32,
    pub hosts: Vec<Host>,
    pub steps: BTreeMap<String, String>,
}

impl Setup {
    pub fn missing(&self, runtime: &str) -> BTreeSet<String> {
        if self.hosts.is_empty() {
            return BTreeSet::from(["probe".into()]);
        }
        self.hosts
            .iter()
            .flat_map(|host| {
                host.missing
                    .get(runtime)
                    .cloned()
                    .unwrap_or_else(|| vec!["probe".into()])
            })
            .collect()
    }
}

impl BootsClient {
    pub async fn runner_setup(&self) -> anyhow::Result<Setup> {
        Ok(self
            .http
            .get(format!("{}/v1/settings/runners/setup", self.base_url))
            .bearer_auth(self.bearer()?)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }
    pub async fn runner_policy(&self) -> anyhow::Result<Value> {
        Ok(self
            .http
            .get(format!("{}/v1/settings/runners", self.base_url))
            .bearer_auth(self.bearer()?)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }
    pub async fn save_display_mode(&self, mode: &str) -> anyhow::Result<()> {
        self.patch_computers(&serde_json::json!({"display_mode":mode}))
            .await
    }

    pub async fn patch_computers(&self, patch: &Value) -> anyhow::Result<()> {
        self.http
            .patch(format!("{}/v1/settings/runners", self.base_url))
            .bearer_auth(self.bearer()?)
            .json(patch)
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn save_runner_policy(&self, policy: &Value) -> anyhow::Result<()> {
        let reply = self
            .http
            .put(format!("{}/v1/settings/runners", self.base_url))
            .bearer_auth(self.bearer()?)
            .json(policy)
            .send()
            .await?;
        match reply.status().as_u16() {
            409 => anyhow::bail!(
                "Check host readiness and drain reserved machines before switching or lowering limits."
            ),
            422 => anyhow::bail!(
                "Check limits, overrides and remaining CPU and RAM after host reserves."
            ),
            _ => {
                reply.error_for_status()?;
            }
        }
        Ok(())
    }
}

#[derive(Deserialize, Clone)]
pub struct Install {
    pub id: String,
    pub runtime: String,
    pub phase: String,
    pub hostname: Option<String>,
    pub online: bool,
    #[serde(default)]
    pub terminal: bool,
    #[serde(default)]
    pub interactive: bool,
    #[serde(default)]
    pub vault_env: bool,
    pub browser_sandbox: Option<bool>,
    pub code: Option<String>,
    pub probe: Value,
    pub plan: Value,
    pub events: Vec<String>,
    pub expires: i64,
}
impl Install {
    pub fn approval(&self) -> Option<Value> {
        let hash = self.plan["approval"].as_str()?;
        (self.online
            && self.phase == "review"
            && self.hostname.is_some()
            && hash.len() == 64
            && self.plan["backend"] == self.runtime)
            .then(|| serde_json::json!({"action":"approve","id":self.id,"approval":hash}))
    }
}
impl BootsClient {
    pub async fn installer(&self, action: Option<Value>) -> anyhow::Result<Option<Install>> {
        let url = format!("{}/v1/settings/runners/install", self.base_url);
        let req = match action {
            Some(data) => self.http.post(url).json(&data),
            None => self.http.get(url),
        };
        let reply = req
            .bearer_auth(self.bearer()?)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await?;
        match reply.status().as_u16() {
            409 => anyhow::bail!(
                "Setup changed, expired or is busy. Drain machines and refresh before retrying."
            ),
            403 => anyhow::bail!("Only the administrator who paired this host can continue."),
            404 => anyhow::bail!("Update Boots Server to enable host setup."),
            _ => Ok(reply.error_for_status()?.json().await?),
        }
    }
}

#[derive(Clone, Deserialize)]
pub struct Computer {
    pub state: String,
    pub runtime: String,
    pub configured: bool,
    pub generation: Option<String>,
    #[serde(default)]
    pub can_stop: bool,
    #[serde(default)]
    pub delegated: bool,
    #[serde(default)]
    pub desktop: bool,
    #[serde(default)]
    pub web: bool,
    pub display_mode: Option<String>,
    pub inventory: Option<String>,
    pub preview: Option<String>,
    pub log: Option<(String, i64)>,
    pub idle_seconds: u32,
}
#[derive(Clone)]
pub enum ComputerAction {
    Inspect,
    Wake,
    Stop(String),
}
impl BootsClient {
    pub async fn computer(&self, bot: &str, action: ComputerAction) -> anyhow::Result<Computer> {
        let url = format!(
            "{}/v1/bots/{}/computer",
            self.base_url,
            uuid::Uuid::parse_str(bot)?
        );
        let req = match action {
            ComputerAction::Inspect => self.http.get(url),
            ComputerAction::Wake => self
                .http
                .post(url)
                .json(&serde_json::json!({"action":"wake"})),
            ComputerAction::Stop(generation) => self
                .http
                .post(url)
                .json(&serde_json::json!({"action":"stop","generation":generation})),
        };
        let reply = req
            .bearer_auth(self.bearer()?)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await?;
        match reply.status().as_u16() {
            404 | 403 => anyhow::bail!("Computer unavailable for this bot or server version."),
            409 => anyhow::bail!("Computer changed or busy. Refresh and try again."),
            429 => {
                anyhow::bail!("All available capacity is reserved. Retry after a machine stops.")
            }
            _ => Ok(reply.error_for_status()?.json().await?),
        }
    }
}

pub fn viewer_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

impl BootsClient {
    pub async fn computer_desktop(&self, bot: &str, body: &Value) -> anyhow::Result<Value> {
        let reply = self
            .http
            .post(format!(
                "{}/v1/bots/{}/computer/desktop",
                self.base_url,
                uuid::Uuid::parse_str(bot)?
            ))
            .bearer_auth(self.bearer()?)
            .timeout(std::time::Duration::from_secs(5))
            .json(body)
            .send()
            .await?;
        match reply.status().as_u16() {
            403 | 404 | 409 => {
                anyhow::bail!("Desktop session ended. Check the computer and reopen it.")
            }
            503 => anyhow::bail!(
                "The guest display stopped. Stop and wake this computer to try again."
            ),
            _ => Ok(reply.error_for_status()?.json().await?),
        }
    }
}
