//! Model discovery uses the same local CLI, home and environment as a turn.
//! No prompts or chat contents are sent to look up a catalog.
use super::{Provider, run, validate_model};
use anyhow::{Context, ensure};
use serde_json::{Value, json};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::Command,
    time::timeout,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub default: bool,
    pub efforts: Vec<Effort>,
}

pub(super) const LEVELS: &[&str] = &[
    "none",
    "minimal",
    "low",
    "medium",
    "high",
    "xhigh",
    "max",
    "ultra",
    "persistent",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effort {
    pub level: String,
    pub id: String,
}

impl Effort {
    pub fn label(&self) -> String {
        if self.level == "xhigh" {
            return "XHigh".into();
        }
        let mut text = self.level.clone();
        text[..1].make_ascii_uppercase();
        text
    }
}

impl Model {
    pub fn matches(&self, id: Option<&str>) -> bool {
        id.is_some_and(|id| id == self.id || self.efforts.iter().any(|e| e.id == id))
    }

    pub fn choice(&self, active: Option<&str>, level: Option<&str>) -> Option<&Effort> {
        self.efforts
            .iter()
            .find(|e| Some(e.level.as_str()) == level)
            .or_else(|| {
                self.efforts
                    .iter()
                    .find(|e| e.id != self.id && Some(e.id.as_str()) == active)
            })
            .or_else(|| self.efforts.iter().find(|e| e.level == "medium"))
            .or_else(|| self.efforts.first())
    }

    fn set_levels(&mut self, values: &Value) {
        for v in values.as_array().into_iter().flatten() {
            if let Some(level) = v.as_str().or_else(|| v["reasoningEffort"].as_str())
                && LEVELS.contains(&level)
                && !self.efforts.iter().any(|e| e.level == level)
            {
                self.efforts.push(Effort {
                    level: level.into(),
                    id: self.id.clone(),
                });
            }
        }
    }
}

impl Provider {
    pub async fn models(self) -> anyhow::Result<Vec<Model>> {
        if self.local() {
            let mut rows = vec![];
            for id in self.local_models().await? {
                let default = rows.is_empty();
                add(&mut rows, &id, &id, default);
            }
            return Ok(rows);
        }
        let dir = tempfile::tempdir()?;
        let mut cmd = self.command(dir.path())?;
        timeout(Duration::from_secs(12), async {
            let mut rows = vec![];
            match self {
                Self::Ollama | Self::LmStudio => unreachable!(),
                Self::Copilot => add(&mut rows, "auto", "Auto · Set a model ID in Settings", true),
                Self::OpenCode => {
                    cmd.args(["models", "--standalone"]);
                    let output = run(&mut cmd, vec![]).await?;
                    for id in std::str::from_utf8(&output)?
                        .lines()
                        .map(str::trim)
                        .filter(|id| id.contains('/') && !id.contains(' '))
                    {
                        add(&mut rows, id, id, false);
                    }
                    // Never pick an arbitrary paid account for the user.
                    if let Some(model) = rows
                        .iter_mut()
                        .find(|m| m.id.starts_with("opencode/") && m.id.ends_with("-free"))
                    {
                        model.default = true;
                    }
                }
                Self::Codex => codex(&mut cmd, &mut rows).await?,
                Self::Claude => {
                    // The same initialization as supportedModels in the SDK.
                    Self::claude_args(&mut cmd);
                    let init = json!({"type":"control_request","request_id":"boots",
                        "request":{"subtype":"initialize"}});
                    let out = run(&mut cmd, format!("{init}\n").into_bytes()).await?;
                    for line in std::str::from_utf8(&out)?.lines() {
                        if let Ok(event) = serde_json::from_str::<Value>(line)
                            && event["type"] == "control_response"
                            && event["response"]["request_id"] == "boots"
                        {
                            claude_models(&mut rows, &event["response"]["response"]["models"]);
                        }
                    }
                }
                Self::Antigravity => {
                    cmd.arg("models");
                    let out = run(&mut cmd, vec![]).await?;
                    antigravity_models(&mut rows, std::str::from_utf8(&out)?);
                }
            }
            ensure!(!rows.is_empty(), "No available models");
            Ok(rows)
        })
        .await?
    }
}

fn add(rows: &mut Vec<Model>, id: &str, name: &str, default: bool) {
    let (id, name) = (id.trim(), name.trim());
    if id.is_empty() || validate_model(id).is_err() || rows.len() >= 512 {
        return;
    }
    if let Some(item) = rows.iter_mut().find(|row| row.id == id) {
        item.default |= default;
        return;
    }
    let label = if name.is_empty() || name.len() > 160 || name.chars().any(char::is_control) {
        id
    } else {
        name
    };
    rows.push(Model {
        id: id.into(),
        name: label.into(),
        default,
        efforts: vec![],
    });
}

fn antigravity_models(rows: &mut Vec<Model>, listing: &str) {
    for line in listing.lines() {
        let Some((id, name)) = line.split_once('\t') else {
            continue;
        };
        let variant = name
            .strip_suffix(')')
            .and_then(|n| n.rsplit_once(" ("))
            .and_then(|(base, label)| {
                let level = label.to_ascii_lowercase();
                let family = id.strip_suffix(&format!("-{level}"))?;
                (LEVELS.contains(&level.as_str()) && !family.is_empty())
                    .then_some((base, family, level))
            });
        let Some((base, family, level)) = variant else {
            add(rows, id, name, false);
            continue;
        };
        if validate_model(id).is_err() {
            continue;
        }
        let group = rows.iter().position(|m| {
            m.name == base
                && m.efforts.first().is_some_and(|e| {
                    e.id.rsplit_once('-')
                        .is_some_and(|(prefix, _)| prefix == family)
                })
        });
        let index = group.unwrap_or_else(|| {
            let i = rows.len();
            add(rows, id, base, false);
            i
        });
        if let Some(row) = rows.get_mut(index)
            && !row.efforts.iter().any(|e| e.level == level)
        {
            if level == "medium" {
                row.id = id.into();
            }
            row.efforts.push(Effort {
                level,
                id: id.into(),
            });
            row.efforts
                .sort_by_key(|e| LEVELS.iter().position(|&l| l == e.level));
        }
    }
}

fn claude_models(rows: &mut Vec<Model>, models: &Value) {
    let Some(models) = models.as_array() else {
        return;
    };
    let default = models
        .iter()
        .find(|m| m["value"] == "default")
        .and_then(|m| m["resolvedModel"].as_str());
    for model in models {
        let Some(alias) = model["value"].as_str().filter(|v| *v != "default") else {
            continue;
        };
        let id = model["resolvedModel"].as_str().unwrap_or(alias);
        let name = model["description"]
            .as_str()
            .and_then(|d| d.split_once(" · "))
            .map(|(name, _)| name)
            .filter(|s| s.len() <= 32 && s.chars().any(|c| c.is_ascii_digit()))
            .or_else(|| model["displayName"].as_str())
            .unwrap_or(id);
        add(rows, id, name, Some(id) == default);
        if let Some(row) = rows.iter_mut().find(|m| m.id == id) {
            row.set_levels(&model["supportedEffortLevels"]);
        }
    }
    if let Some(id) = default {
        add(rows, id, id, true);
    }
}

fn codex_models(rows: &mut Vec<Model>, page: &Value) {
    for model in page["data"].as_array().into_iter().flatten() {
        if model["hidden"] == true {
            continue;
        }
        if let Some(id) = model["model"].as_str().or_else(|| model["id"].as_str()) {
            add(
                rows,
                id,
                model["displayName"].as_str().unwrap_or(id),
                model["isDefault"] == true,
            );
            if let Some(row) = rows.iter_mut().find(|m| m.id == id) {
                row.set_levels(&model["supportedReasoningEfforts"]);
            }
        }
    }
}

async fn codex(cmd: &mut Command, rows: &mut Vec<Model>) -> anyhow::Result<()> {
    let mut child = cmd
        .args(["app-server", "--listen", "stdio://"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().context("Missing app server stdin")?;
    let output = child.stdout.take().context("Missing app server stdout")?;
    let mut lines = BufReader::new(output.take(4 * 1024 * 1024)).lines();
    let mut request = json!({"method":"initialize","params":{"clientInfo":{
        "name":"boots","version":env!("CARGO_PKG_VERSION")}}});
    for id in 1..=9 {
        request["id"] = id.into();
        input.write_all(format!("{request}\n").as_bytes()).await?;
        let result = loop {
            let line = lines.next_line().await?.context("Codex stopped")?;
            let frame: Value = serde_json::from_str(&line)?;
            if frame["id"] == id {
                break frame
                    .get("result")
                    .cloned()
                    .context("Codex refused model discovery")?;
            }
        };
        let mut params = json!({"includeHidden":false,"limit":100});
        if id == 1 {
            input.write_all(b"{\"method\":\"initialized\"}\n").await?;
        } else {
            codex_models(rows, &result);
            let Some(cursor) = result["nextCursor"].as_str().filter(|s| !s.is_empty()) else {
                break;
            };
            params["cursor"] = cursor.into();
        }
        request = json!({"method":"model/list","params":params});
    }
    drop(input);
    let _ = child.kill().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogs_keep_visible_ids_and_resolve_aliases() {
        let mut rows = vec![];
        codex_models(
            &mut rows,
            &json!({"data":[
            {"id":"secret","hidden":true},{"model":"one","displayName":"One","isDefault":true},
            {"model":"--flag"},{"model":"one"}]}),
        );
        assert_eq!(
            rows,
            [Model {
                id: "one".into(),
                name: "One".into(),
                default: true,
                efforts: vec![]
            }]
        );
        rows.clear();
        claude_models(
            &mut rows,
            &json!([
                {"value":"default","resolvedModel":"claude-opus-1"},
                {"value":"opus","resolvedModel":"claude-opus-1","displayName":"Opus","description":"Opus 1 · Test"},
                {"value":"sonnet[1m]","displayName":"Sonnet"}
            ]),
        );
        assert_eq!(rows.len(), 2);
        assert!(rows[0].default);
        assert_eq!(rows[0].id, "claude-opus-1");
        assert_eq!(rows[0].name, "Opus 1");
        rows.clear();
        antigravity_models(
            &mut rows,
            "Fetching available models...\nmodel-high\tModel (High)\r\n",
        );
        antigravity_models(
            &mut rows,
            "model-low\tModel (Low)\nmodel-medium\tModel (Medium)\nother\tOrchestrator (Carbon)",
        );
        assert_eq!(rows.len(), 2);
        let row = &rows[0];
        assert_eq!(row.name, "Model");
        assert_eq!(row.id, "model-medium");
        assert_eq!(row.choice(None, None).unwrap().level, "medium");
        assert_eq!(row.choice(Some("model-low"), None).unwrap().level, "low");
        assert_eq!(rows[1].name, "Orchestrator (Carbon)");
    }

    #[test]
    fn native_levels_choose_medium_and_keep_explicit_choice() {
        let mut rows = vec![];
        codex_models(
            &mut rows,
            &json!({"data":[{"model":"test","supportedReasoningEfforts":[{"reasoningEffort":"high"},{"reasoningEffort":"medium"}]}]}),
        );
        claude_models(
            &mut rows,
            &json!([{"value":"opus","supportedEffortLevels":["high","medium"]}]),
        );
        for row in rows {
            assert_eq!(row.choice(None, None).unwrap().level, "medium");
            assert_eq!(row.choice(None, Some("high")).unwrap().level, "high");
        }
    }

    #[tokio::test]
    #[ignore = "read installed providers' model listings without generating a chat"]
    async fn installed_catalogs() -> anyhow::Result<()> {
        for p in Provider::ALL {
            let models = p.models().await?;
            println!(
                "{}: {} models, default {:?}",
                p.label(),
                models.len(),
                models.iter().find(|m| m.default)
            );
        }
        Ok(())
    }
}
