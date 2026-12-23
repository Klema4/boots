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
