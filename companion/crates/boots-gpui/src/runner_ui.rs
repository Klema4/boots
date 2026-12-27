mod host;
mod panel;
use crate::{app::BootsApp, line_input::LineInput, runtime};
use boots_client::runners::{Install, Setup};
use gpui::{AppContext, Context, Entity};
use serde_json::Value;
use serde_json::json;

const FIELDS: [(&str, &str); 9] = [
    ("/vm/vcpu", "vCPU / machine"),
    ("/vm/ram_mib", "RAM (MiB)"),
    ("/vm/disk_mib", "Disk (MiB)"),
    ("/max_vms", "Max machines"),
    ("/idle_seconds", "Idle (sec)"),
    ("/cpu_budget", "Host CPU"),
    ("/ram_budget_mib", "Host RAM (MiB)"),
    ("/reserve_cpu", "Reserve CPU"),
    ("/reserve_ram_mib", "Reserve MiB"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Destination {
    Linux,
    Local,
}

#[derive(Default)]
pub(crate) struct RunnerUi {
    destination: Option<Destination>,
    ssh: Option<Entity<LineInput>>,
    diagnostics: bool,
    advanced: bool,
    detecting: bool,
    connect_at_launch: bool,
    lab_state: String,
    helper: Option<tokio::process::Child>,
    enable_when_ready: Option<String>,
    install: Option<Install>,
    installing: bool,
    sequence: u64,
    policy: Option<Value>,
    setup: Option<Setup>,
    fields: Vec<Entity<LineInput>>,
    selected: String,
    busy: bool,
    message: String,
}

fn edited(mut policy: Value, selected: &str, values: Vec<String>) -> anyhow::Result<Value> {
    anyhow::ensure!(values.len() == FIELDS.len(), "Reload sandbox settings.");
    policy["runtime"] = selected.into();
    for ((path, label), value) in FIELDS.iter().zip(values) {
        let n = value
            .trim()
            .parse::<u32>()
            .map_err(|_| anyhow::anyhow!("Enter a whole number for {label}."))?;
        *policy
            .pointer_mut(path)
            .ok_or_else(|| anyhow::anyhow!("Update Boots Server."))? = n.into();
    }
    Ok(policy)
}

fn server_origin(base: &str) -> Option<String> {
    let url = url::Url::parse(base).ok()?;
    if !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let origin = url.origin().ascii_serialization();
    (url.scheme() == "https" || origin == "http://127.0.0.1:8080").then_some(origin)
}

impl RunnerUi {
    pub(crate) fn at_launch(paired: bool) -> Self {
        Self {
            connect_at_launch: paired
                && std::env::args_os()
                    .nth(1)
                    .is_some_and(|arg| arg == "--connect-lab"),
            ..Default::default()
        }
    }

    fn accept_session(&mut self, mut next: Option<Install>, retry: bool) {
        let changed = self.install.as_ref().map(|w| &w.id) != next.as_ref().map(|w| &w.id);
        if changed || next.is_none() {
            if !retry || next.is_none() {
                self.helper = None;
            }
            self.enable_when_ready = None;
            self.diagnostics = false;
        }
        if let Some(w) = &mut next {
            self.selected = w.runtime.clone();
            if !changed && w.phase == "pairing" && w.code.is_none() {
                w.code = self.install.as_mut().and_then(|old| old.code.take());
            }
            if w.phase == "ready"
                && self
                    .policy
                    .as_ref()
                    .is_some_and(|p| p["runtime"] != w.runtime)
            {
                self.advanced = true;
            }
        }
        self.install = next;
    }
}

impl BootsApp {
    fn save_computer_option(&mut self, key: &'static str, value: Value, cx: &mut Context<Self>) {
        if !self.admin() || self.runner_ui.busy {
            return;
        }
        let Ok(client) = self.client() else { return };
        let account = self.creds.as_ref().map(|c| c.paired_at.clone());
        self.runner_ui.busy = true;
        self.runner_ui.message.clear();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let patch = json!({(key):value});
            let result = runtime::run(async move { client.patch_computers(&patch).await }).await;
            let _ = this.update(cx, |app, cx| {
                if app.creds.as_ref().map(|c| &c.paired_at) != account.as_ref() {
                    return;
                }
                let ui = &mut app.runner_ui;
                ui.busy = false;
                if result.is_ok() {
                    if let Some(policy) = &mut ui.policy {
                        policy[key] = value
                    }
                    app.refresh_computer(cx);
                } else {
                    ui.message = if key == "web" {
                        "Stop running bot computers before changing web access. Then try again."
                    } else if key == "vault_env" {
                        "Could not save Vault connections. Check the server and try again."
                    } else {
                        "Could not save display mode. Check the server and try again."
                    }
                    .into();
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn update_runners(&mut self, save: bool, cx: &mut Context<Self>) {
        if !self.admin() || self.runner_ui.busy {
            return;
        }
        let Ok(client) = self.client() else { return };
        let account = self.creds.as_ref().map(|c| c.paired_at.clone());
        let ui = &mut self.runner_ui;
        let draft = if save {
            let Some(policy) = ui.policy.clone() else {
                return;
            };
            let values = ui
                .fields
                .iter()
                .map(|f| f.read(cx).content.to_string())
                .collect();
            match edited(policy, &ui.selected, values) {
                Ok(draft) => Some(draft),
                Err(e) => {
                    ui.message = e.to_string();
                    cx.notify();
                    return;
                }
            }
        } else {
            None
        };
        let load = ui.policy.is_none();
        ui.busy = true;
        if !ui.installing {
            ui.message.clear();
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move {
                let policy = if let Some(draft) = draft {
                    client.save_runner_policy(&draft).await?;
                    Some(draft)
                } else {
                    Some(client.runner_policy().await?)
                };
                let setup = client.runner_setup().await;
                Ok((policy, setup))
            })
            .await;
            let _ = this.update(cx, |app, cx| {
                if app.creds.as_ref().map(|c| &c.paired_at) != account.as_ref() {
                    return;
                }
                let ui = &mut app.runner_ui;
                ui.busy = false;
                match result {
                    Ok((policy, setup)) => {
                        if let Some(p) = policy {
                            if load {
                                if ui.install.is_none() && ui.selected.is_empty() {
                                    ui.selected =
                                        p["runtime"].as_str().unwrap_or("docker").to_owned();
                                }
                                ui.fields = FIELDS
                                    .iter()
                                    .map(|(key, _)| {
                                        let value = p
                                            .pointer(key)
                                            .map(Value::to_string)
                                            .unwrap_or_default();
                                        cx.new(|cx| LineInput::new(value, "", cx))
                                    })
                                    .collect();
                            }
                            ui.policy = Some(p);
                        }
                        ui.setup = setup.ok();
                        if save || ui.setup.is_none() {
                            ui.message = match (save, ui.setup.is_some()) {
                                (true, true) => "Limits saved.",
                                (true, false) => "Saved. Refresh host status.",
                                _ => "Host status unavailable. Refresh to retry.",
                            }
                            .into();
                        }
                    }
                    Err(e) => ui.message = e.to_string(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn origin(&self) -> Option<String> {
        server_origin(&self.creds.as_ref()?.base_url)
    }

    fn supports_lima(&self) -> bool {
        cfg!(all(target_os = "macos", target_arch = "aarch64"))
            && self.admin()
            && self.origin().is_some()
    }

    pub(crate) fn open_computers(&mut self, cx: &mut Context<Self>) {
        if !self.admin() {
            return;
        }
        self.runner_ui
            .ssh
            .get_or_insert_with(|| cx.new(|cx| LineInput::new("", "boots@server.example.com", cx)));
        self.detect_lab(cx);
        self.update_runners(false, cx);
        self.install_action(None, cx);
    }

    pub(crate) fn select_server(&mut self, cx: &mut Context<Self>) {
        if self.runner_ui.helper.is_none() {
            self.runner_ui.destination = Some(Destination::Linux);
        }
        cx.notify();
    }

    pub(crate) fn detect_lab(&mut self, cx: &mut Context<Self>) {
        if !self.supports_lima() || self.runner_ui.detecting {
            return;
        }
        let account = self.creds.as_ref().map(|c| c.paired_at.clone());
        self.runner_ui.detecting = true;
        cx.spawn(async move |this, cx| {
            let state = runtime::run(host::status())
                .await
                .unwrap_or_else(|_| "unknown".into());
            let _ = this.update(cx, |app, cx| {
                if app.creds.as_ref().map(|c| c.paired_at.clone()) != account {
                    return;
                }
                app.runner_ui.detecting = false;
                app.runner_ui.lab_state = state;
                // Explicit local development launch only. Never approve a build.
                if std::mem::take(&mut app.runner_ui.connect_at_launch)
                    && app.runner_ui.lab_state == "running"
                    && app.origin().as_deref() == Some("http://127.0.0.1:8080")
                    && app.runner_ui.install.is_none()
                    && app.runner_ui.helper.is_none()
                {
                    app.runner_ui.destination = Some(Destination::Local);
                    app.start_host(None, true, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn lab_found(&self) -> bool {
        self.supports_lima() && matches!(self.runner_ui.lab_state.as_str(), "running" | "stopped")
    }

    fn monitor_host(&mut self, cx: &mut Context<Self>) {
        let Some(pid) = self.runner_ui.helper.as_ref().and_then(|p| p.id()) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(3))
                    .await;
                let live = this.update(cx, |app, cx| {
                    let ui = &mut app.runner_ui;
                    let Some(child) = ui.helper.as_mut().filter(|p| p.id() == Some(pid)) else {
                        return false;
                    };
                    if ui.installing || matches!(child.try_wait(), Ok(None)) {
                        return true;
                    }
                    ui.sequence += 1;
                    ui.accept_session(None, false);
                    ui.message = "Host disconnected. Check the Linux account and network, then reconnect.".into();
                    app.refresh_computer(cx);
                    cx.notify();
                    false
                }).unwrap_or(false);
                if !live {
                    break;
                }
            }
        }).detach();
    }

    pub(crate) fn start_lab(&mut self, cx: &mut Context<Self>) {
        if self.supports_lima() && self.runner_ui.helper.is_none() {
            self.runner_ui.destination = Some(Destination::Local);
            self.start_host(None, false, cx);
        }
    }

    fn start_host(&mut self, ssh: Option<String>, enable_when_ready: bool, cx: &mut Context<Self>) {
        if !self.admin() || self.runner_ui.installing || self.runner_ui.helper.is_some() {
            return;
        }
        let Some(origin) = self.origin() else { return };
        let Ok(client) = self.client() else { return };
        let account = self.creds.as_ref().map(|c| c.paired_at.clone());
        let ui = &mut self.runner_ui;
        let local = ssh.is_none();
        if ssh.as_deref() == Some("") {
            ui.message = "Enter a trusted SSH host or an alias from your SSH configuration.".into();
            cx.notify();
            return;
        }
        let mode = if !local && ui.selected == "kvm" {
            "kvm"
        } else {
            "docker"
        };
        ui.installing = true;
        ui.sequence += 1;
        let seq = ui.sequence;
        ui.message = if local {
            "Preparing boots-lab…"
        } else {
            "Connecting over SSH…"
        }
        .into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let prepared = runtime::run(async move {
                let child = host::prepare(origin, ssh).await?;
                Ok((client, child))
            })
            .await;
            let current = |app: &BootsApp| {
                app.admin()
                    && app.runner_ui.sequence == seq
                    && app.creds.as_ref().map(|c| c.paired_at.clone()) == account
            };
            if !this.update(cx, |app, _| current(app)).unwrap_or(false) {
                return;
            }
            let result = match prepared {
                Err(e) => Err(e),
                Ok((client, child)) => {
                    runtime::run(async move {
                        let mut w = client
                            .installer(Some(json!({"action":"begin","runtime":mode})))
                            .await?
                            .ok_or_else(|| anyhow::anyhow!("No setup session."))?;
                        let code = w
                            .code
                            .take()
                            .ok_or_else(|| anyhow::anyhow!("No pairing code."))?;
                        let child = host::pair(child, code).await?;
                        Ok((child, w))
                    })
                    .await
                }
            };
            let _ = this.update(cx, |app, cx| {
                if !current(app) {
                    return;
                }
                let ui = &mut app.runner_ui;
                ui.installing = false;
                match result {
                    Ok((child, w)) => {
                        ui.helper = Some(child);
                        if local && enable_when_ready {
                            ui.enable_when_ready = Some(w.id.clone());
                        }
                        ui.install = Some(w);
                        ui.selected = mode.into();
                        if local {
                            ui.lab_state = "running".into();
                        }
                        app.monitor_host(cx);
                        app.install_action(None, cx);
                    }
                    Err(e) => ui.message = e.to_string(),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[test]
fn admin_edits_preserve_overrides_and_reject_invalid_numbers() {
    let original = serde_json::json!({"runtime":"docker","vm":{"vcpu":1,"ram_mib":1024,"disk_mib":4096},"max_vms":1,"idle_seconds":60,"cpu_budget":4,"ram_budget_mib":8192,"reserve_cpu":1,"reserve_ram_mib":1024,"overrides":{"bot":{"vcpu":2}}});
    let mut values: Vec<_> = FIELDS
        .iter()
        .map(|(k, _)| original.pointer(k).unwrap().to_string())
        .collect();
    values[4] = "30".into();
    let changed = edited(original.clone(), "kvm", values.clone()).unwrap();
    assert_eq!(changed["runtime"], "kvm");
    assert_eq!(changed["idle_seconds"], 30);
    assert_eq!(changed["overrides"], original["overrides"]);
    values[4] = "-1".into();
    assert!(edited(original, "docker", values).is_err());
}

const BOOTSTRAP: &str = "python3 -I scripts/boots-setup.py";
impl BootsApp {
    fn install_action(&mut self, mut action: Option<Value>, cx: &mut Context<Self>) {
        if !self.admin() || self.runner_ui.installing {
            return;
        }
        let Ok(client) = self.client() else { return };
        let account = self.creds.as_ref().map(|c| c.paired_at.clone());
        let ui = &mut self.runner_ui;
        ui.sequence += 1;
        let seq = ui.sequence;
        ui.installing = true;
        ui.message.clear();
        cx.notify();
        cx.spawn(async move |this, cx| {
            for _ in 0..1200 {
                let api = client.clone();
                let request = action.take();
                // A successful retry rotates the plan ID but keeps the same helper.
                let retry = request.as_ref().is_some_and(|r| r["action"] == "retry");
                let result = runtime::run(async move { api.installer(request).await }).await;
                let again = this
                    .update(cx, |app, cx| {
                        if app.creds.as_ref().map(|c| c.paired_at.clone()) != account
                            || !app.admin()
                            || app.runner_ui.sequence != seq
                        {
                            return false;
                        }
                        let ui = &mut app.runner_ui;
                        ui.installing = false;
                        cx.notify();
                        match result {
                            Err(e) => {
                                ui.enable_when_ready = None;
                                ui.message = e.to_string();
                                false
                            }
                            Ok(v) => {
                                let again = v.as_ref().is_some_and(|w| {
                                    !matches!(
                                        w.phase.as_str(),
                                        "expired" | "failed" | "ready" | "connected" | "blocked"
                                    )
                                });
                                ui.accept_session(v, retry);
                                if !again
                                    && let Some(id) = ui.enable_when_ready.take()
                                    && ui.install.as_ref().is_some_and(|w| {
                                        w.id == id && w.phase == "ready" && w.online
                                    })
                                {
                                    app.install_action(
                                        Some(json!({"action":"connect","id":id})),
                                        cx,
                                    );
                                    return false;
                                }
                                if !again {
                                    app.refresh_computer(cx);
                                    app.update_runners(false, cx);
                                }
                                again
                            }
                        }
                    })
                    .unwrap_or(false);
                if !again {
                    break;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(2))
                    .await;
                if !this
                    .update(cx, |a, _| {
                        a.runner_ui.sequence == seq
                            && a.admin()
                            && a.creds.as_ref().map(|c| c.paired_at.clone()) == account
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
    }
}

#[test]
fn wizard_only_offers_approval_for_a_connected_review() {
    let mut w:Install=serde_json::from_value(json!({"id":"test","phase":"review","online":true,"runtime":"kvm","hostname":"node","probe":{},"events":[],"expires":1,"plan":{"backend":"kvm","approval":"a".repeat(64)}})).unwrap();
    assert_eq!(w.approval().unwrap()["id"], "test");
    w.online = false;
    assert!(w.approval().is_none());
    w.online = true;
    for phase in [
        "pairing", "blocked", "applying", "expired", "failed", "ready",
    ] {
        w.phase = phase.into();
        assert!(w.approval().is_none());
    }
}

#[test]
fn accepts_verified_origins_and_only_the_supported_development_server() {
    assert_eq!(
        server_origin("https://boots.example.com:443/").as_deref(),
        Some("https://boots.example.com")
    );
    assert!(server_origin("http://127.0.0.1:8080").is_some());
    for origin in [
        "http://boots.example.com",
        "http://127.0.0.1:8000",
        "https://name@boots.example.com",
        "https://boots.example.com/api",
        "https://boots.example.com?key=1",
    ] {
        assert!(server_origin(origin).is_none());
    }
}

#[test]
fn pairing_code_and_build_approval_stay_in_the_original_session() {
    let mut ui = RunnerUi::default();
    let mut w:Install=serde_json::from_value(json!({"id":"first","phase":"pairing","online":false,"runtime":"docker","probe":null,"plan":null,"events":[],"expires":123,"code":"code"})).unwrap();
    ui.accept_session(Some(w.clone()), false);
    w.code = None;
    ui.accept_session(Some(w.clone()), false);
    assert_eq!(ui.install.as_ref().unwrap().code.as_deref(), Some("code"));
    ui.enable_when_ready = Some("first".into());
    w.id = "second".into();
    ui.accept_session(Some(w), false);
    assert!(ui.enable_when_ready.is_none());
    assert!(ui.install.unwrap().code.is_none());
}
