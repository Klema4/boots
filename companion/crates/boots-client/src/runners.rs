use super::BootsClient;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub struct Host {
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
