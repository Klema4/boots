use crate::{
    app::BootsApp,
    line_input::{LineInput, labeled_field},
    runtime, theme,
    widgets::{compact_button, panel},
};
use boots_client::runners::{Install, Setup};
use gpui::ClipboardItem;
use gpui::{Context, Entity, Hsla, div, prelude::*, px};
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

#[derive(Default)]
pub(crate) struct RunnerUi {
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

impl BootsApp {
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
        ui.message.clear();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move {
                let policy = if let Some(draft) = draft {
                    client.save_runner_policy(&draft).await?;
                    Some(draft)
                } else if load {
                    Some(client.runner_policy().await?)
                } else {
                    None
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
                        ui.message = match (save, ui.setup.is_some()) {
                            (true, true) => "Limits saved.",
                            (true, false) => "Saved. Refresh host status.",
                            (false, false) => "Host status unavailable. Refresh to retry.",
                            _ => "",
                        }
                        .into();
                    }
                    Err(e) => ui.message = e.to_string(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn runner_panel(&self, accent: Hsla, cx: &Context<Self>) -> impl IntoElement {
        let ui = &self.runner_ui;
        let mut body = panel()
            .p(px(14.))
            .gap(px(10.))
            .text_size(px(13.))
            .text_color(theme::text_secondary());
        let label = match (ui.busy, ui.policy.is_some()) {
            (true, _) => "Working…",
            (false, true) => "Refresh status",
            _ => "Check hosts",
        };
        let mut header = div().flex().items_center().justify_between().gap(px(8.));
        if let Some(s) = &ui.setup {
            header = header.child(format!(
                "{} active · {} idle · {} stopping · {} queued",
                s.active, s.idle, s.stopping, s.queued
            ));
        } else {
            header = header.child("Server runtime and resource limits");
        }
        body = body.child(header.child(compact_button(
            "runner-refresh",
            label,
            None,
            !ui.busy,
            cx.listener(|app, _, _, cx| app.update_runners(false, cx)),
        )));
        if !ui.message.is_empty() {
            body = body.child(ui.message.clone())
        }

        let mut choices = div().flex().items_center().gap(px(8.));
        for (key, name) in [("docker", "Docker"), ("kvm", "QEMU/KVM")] {
            choices = choices.child(compact_button(
                format!("runner-{key}"),
                name,
                (ui.selected == key || (key == "docker" && ui.selected.is_empty()))
                    .then_some(accent),
                !ui.busy && !ui.installing && ui.install.is_none(),
                cx.listener(move |app, _, _, cx| {
                    app.runner_ui.selected = key.into();
                    app.runner_ui.message.clear();
                    cx.notify();
                }),
            ));
        }
        body = body.child(choices);
        body = body.child(self.install_panel(accent, cx));
        let Some(policy) = ui.policy.as_ref() else {
            return body;
        };
        if ui.selected == "kvm" {
            body = body.child("Each guest reserves an extra 256 MiB for QEMU.");
        }
        let mut can_save = false;
        if let Some(setup) = &ui.setup {
            let mut missing = setup.missing(&ui.selected);
            if setup.hosts.is_empty()
                && ui
                    .install
                    .as_ref()
                    .is_some_and(|w| w.phase == "ready" && w.online && w.runtime == ui.selected)
            {
                missing.clear();
            }
            let switching = policy["runtime"] != ui.selected;
            let reserved = setup.active + setup.idle + setup.stopping;
            can_save = !switching || (missing.is_empty() && reserved == 0);
            for host in &setup.hosts {
                let name = host.hostname.as_deref().unwrap_or("No current hostname");
                body = body.child(format!(
                    "CLI supervisor · {name} · {} · {}",
                    host.owner.chars().take(8).collect::<String>(),
                    if host.missing.get(&ui.selected).is_some_and(Vec::is_empty) {
                        "Ready"
                    } else {
                        "Unavailable"
                    }
                ));
            }
            if switching && !missing.is_empty() {
                body=body.child("Every registered supervisor must support the selected runtime before switching.");
            }
            if switching && reserved > 0 {
                body = body.child("Wait for all machines to stop before switching.")
            }
        }
        for (row, fields) in ui.fields.chunks(3).enumerate() {
            let mut line = div().flex().w_full().gap(px(8.));
            for (col, input) in fields.iter().enumerate() {
                line = line.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(labeled_field(FIELDS[row * 3 + col].1, input.clone())),
                );
            }
            body = body.child(line);
        }
        let overrides = policy["overrides"].as_object().map_or(0, |map| map.len());
        body.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(format!("{overrides} bot overrides preserved"))
                .child(compact_button(
                    "runner-save",
                    "Save limits",
                    Some(accent),
                    can_save && !ui.busy,
                    cx.listener(|app, _, _, cx| app.update_runners(true, cx)),
                )),
        )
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
fn setup_title(mode: &str) -> &'static str {
    if mode == "kvm" {
        "Set up QEMU/KVM"
    } else {
        "Set up Docker"
    }
}
fn copy_button(
    id: &'static str,
    label: &'static str,
    value: String,
    cx: &Context<BootsApp>,
) -> impl IntoElement {
    compact_button(
        id,
        label,
        None,
        true,
        cx.listener(move |_, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
        }),
    )
}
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
                                ui.message = e.to_string();
                                false
                            }
                            Ok(mut v) => {
                                if let Some(w) = &mut v {
                                    ui.selected = w.runtime.clone();
                                    if w.phase == "pairing" && w.code.is_none() {
                                        w.code = ui
                                            .install
                                            .as_ref()
                                            .filter(|old| old.id == w.id)
                                            .and_then(|old| old.code.clone());
                                    }
                                }
                                let again = v.as_ref().is_some_and(|w| {
                                    !matches!(
                                        w.phase.as_str(),
                                        "expired" | "failed" | "ready" | "connected"
                                    )
                                });
                                ui.install = v;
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

    fn install_panel(&self, accent: Hsla, cx: &Context<Self>) -> impl IntoElement {
        let ui = &self.runner_ui;
        let mut body = div().flex().flex_col().gap(px(7.)).min_w_0();
        let row = || div().flex().flex_wrap().items_center().gap(px(6.));
        let mode = if ui.selected == "kvm" {
            "kvm"
        } else {
            "docker"
        };
        let enabled = !ui.installing && !ui.busy;
        let Some(w) = &ui.install else {
            return body.child(
                row()
                    .child(compact_button(
                        "setup-begin",
                        setup_title(mode),
                        Some(accent),
                        enabled,
                        cx.listener(move |app, _, _, cx| {
                            app.install_action(Some(json!({"action":"begin","runtime":mode})), cx);
                            app.update_runners(false, cx);
                        }),
                    ))
                    .child(compact_button(
                        "setup-resume",
                        "Resume setup",
                        None,
                        enabled,
                        cx.listener(|app, _, _, cx| app.install_action(None, cx)),
                    )),
            );
        };
        let state = match w.phase.as_str() {
            "pairing" => "1 · Connect the Linux host",
            "inspecting" => "2 · Checking this host and calculating the plan…",
            "blocked" => "2 · Resolve missing prerequisites on the host and retry.",
            "review" => "3 · Review the build plan. Approval expires in five minutes.",
            "approved" => "4 · Waiting for this host to accept approval…",
            "applying" => "4 · Building on the paired host…",
            "ready" => "5 · Host checks passed.",
            "connecting" => "Connecting the Computer service…",
            "connected" => "Computer service connected. Keep the helper running.",
            "failed" => {
                "Build or probe failed. Check permissions, disk space and build inputs before retrying."
            }
            "expired" => "Setup expired. Retry the check or pair again.",
            _ => "Refresh setup",
        };
        body = body.child(div().text_color(theme::text_primary()).child(state));
        if w.phase == "pairing" {
            let origin = self
                .creds
                .as_ref()
                .and_then(|c| url::Url::parse(&c.base_url).ok())
                .map(|u| u.origin().ascii_serialization())
                .unwrap_or_default();
            body=body.child("From a trusted Boots checkout on the target host, run this once as a non-root user with Python 3.11+. Keep the terminal open.")
                .child(BOOTSTRAP).child(format!("Enter {origin} and the single-use code at the prompts. Code expires in five minutes."));
            if let Some(code) = w.code.clone() {
                body = body.child(
                    row()
                        .child(copy_button(
                            "copy-bootstrap",
                            "Copy command",
                            BOOTSTRAP.into(),
                            cx,
                        ))
                        .child(copy_button("copy-origin", "Copy server", origin, cx))
                        .child(copy_button("copy-setup", "Copy code", code, cx)),
                );
            } else {
                body = body.child("The code was shown once. Close and start again for a new code.")
            }
        }
        if let Some(host) = &w.hostname {
            body = body.child(format!(
                "Host · {host} · {}",
                if w.online { "Online" } else { "Offline" }
            ));
        }
        if let Some(checks) = w.probe.as_object() {
            let mut present = vec![];
            let mut missing = vec![];
            for (key, label) in [
                ("linux", "Linux"),
                ("python", "Python 3.11+"),
                ("unprivileged", "Non-root user"),
                ("curl", "curl"),
                ("docker", "Docker 24+"),
                ("cgroups", "Docker limits"),
                ("image", "Worker image"),
                ("kvm", "KVM API 12"),
                ("qemu", "QEMU 7.2+"),
                ("systemd_user", "systemd user"),
                ("cgroup_v2", "cgroups v2"),
                ("assets_verified", "Verified VM assets"),
            ] {
                if mode == "docker" && key == "kvm" {
                    break;
                }
                if checks.get(key) == Some(&Value::Bool(true)) {
                    present.push(label)
                } else {
                    missing.push((key, label))
                }
            }
            body = body.child(format!("Available · {}", present.join(", ")));
            if !missing.is_empty() {
                body = body.child(format!(
                    "Missing · {}",
                    missing
                        .iter()
                        .map(|(_, l)| *l)
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
            if w.phase == "blocked" {
                for (key, _) in missing {
                    if let Some(step) = ui.setup.as_ref().and_then(|s| s.steps.get(key)) {
                        body = body.child(step.clone())
                    }
                }
                let cmd = if mode == "kvm" {
                    "apt-get -s install python3 curl docker.io qemu-system-x86 systemd"
                } else {
                    "apt-get -s install python3 curl docker.io"
                };
                body=body.child("On Debian, review package changes with a dry run. Install approved packages in your host console. Boots never requests sudo credentials. Existing VM assets require a fresh worker directory.")
                    .child(row().child(copy_button("copy-package-check","Copy Debian dry run",cmd.into(),cx)));
            }
        }
        if !w.plan.is_null() {
            let plan = &w.plan;
            let hash = plan["approval"].as_str().unwrap_or_default();
            body=body.child(format!("{} · Build and tag boots-worker:local from pinned Debian sources. This can download packages and consume disk space.",plan["arch"].as_str().unwrap_or_default()));
            if mode == "kvm" {
                body=body.child("Create vm-assets with a kernel, initrd and a 1 GiB read-only disk. Existing VM assets will not be overwritten.")
            }
            body = body
                .child("Plan SHA-256")
                .child(
                    div()
                        .text_size(px(12.))
                        .child(hash.chars().take(32).collect::<String>()),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .child(hash.chars().skip(32).collect::<String>()),
                )
                .child(row().child(copy_button(
                    "copy-plan",
                    "Copy full plan",
                    serde_json::to_string_pretty(plan).unwrap_or_default(),
                    cx,
                )));
        }
        if !w.events.is_empty() {
            body = body.child(format!(
                "Build log · {}",
                w.events
                    .iter()
                    .rev()
                    .take(6)
                    .rev()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" → ")
            ));
        }
        let mut actions = row();
        let id = w.id.clone();
        if w.phase == "ready" && w.online {
            if ui
                .policy
                .as_ref()
                .is_some_and(|p| p["runtime"] == w.runtime)
            {
                body=body.child("Allow private bot owners on this server to wake isolated computers here. Only workspace inventory and preview.png are returned. Keep the helper open.");
                let connect = w.id.clone();
                actions = actions.child(compact_button(
                    "connect-worker",
                    "Enable computers",
                    Some(accent),
                    enabled,
                    cx.listener(move |app, _, _, cx| {
                        app.install_action(Some(json!({"action":"connect","id":connect})), cx)
                    }),
                ));
            } else {
                body = body.child("Save limits below to switch the server runtime first.");
            }
        }
        if let Some(request) = w.approval() {
            actions = actions.child(compact_button(
                "approve-build",
                "Approve & build",
                Some(accent),
                enabled,
                cx.listener(move |app, _, _, cx| app.install_action(Some(request.clone()), cx)),
            ));
        }
        if w.online
            && matches!(
                w.phase.as_str(),
                "blocked" | "failed" | "expired" | "review" | "ready"
            )
        {
            let retry = id.clone();
            actions = actions.child(compact_button(
                "retry-plan",
                "Retry checks",
                None,
                enabled,
                cx.listener(move |app, _, _, cx| {
                    app.install_action(Some(json!({"action":"retry","id":retry})), cx)
                }),
            ));
        }
        actions = actions.child(compact_button(
            "poll-setup",
            "Refresh",
            None,
            enabled,
            cx.listener(|app, _, _, cx| app.install_action(None, cx)),
        ));
        if !matches!(w.phase.as_str(), "applying" | "approved") {
            actions = actions.child(compact_button(
                "close-setup",
                if w.phase == "connected" {
                    "Disconnect"
                } else {
                    "Close"
                },
                None,
                enabled,
                cx.listener(move |app, _, _, cx| {
                    app.install_action(Some(json!({"action":"close","id":id})), cx)
                }),
            ));
        }
        body.child(actions)
    }
}

#[test]
fn wizard_only_offers_approval_for_a_connected_review() {
    assert_eq!(setup_title("kvm"), "Set up QEMU/KVM");
    assert_eq!(setup_title("docker"), "Set up Docker");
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
