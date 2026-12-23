use crate::{
    app::BootsApp,
    line_input::{LineInput, labeled_field},
    runtime, theme,
    widgets::{compact_button, panel},
};
use boots_client::runners::Setup;
use gpui::{Context, Entity, Hsla, div, prelude::*, px};
use serde_json::Value;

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
    fn update_runners(&mut self, save: bool, cx: &mut Context<Self>) {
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
                                ui.selected = p["runtime"].as_str().unwrap_or_default().to_owned();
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
        let Some(policy) = ui.policy.as_ref() else {
            return body;
        };
        let mut choices = div().flex().items_center().gap(px(8.));
        for (key, name) in [("docker", "Docker"), ("kvm", "QEMU/KVM")] {
            choices = choices.child(compact_button(
                format!("runner-{key}"),
                name,
                (ui.selected == key).then_some(accent),
                !ui.busy,
                cx.listener(move |app, _, _, cx| {
                    app.runner_ui.selected = key.into();
                    app.runner_ui.message.clear();
                    cx.notify();
                }),
            ));
        }
        body = body.child(choices);
        if ui.selected == "kvm" {
            body = body.child("Each guest reserves an extra 256 MiB for QEMU.");
        }
        let mut can_save = false;
        if let Some(setup) = &ui.setup {
            let missing = setup.missing(&ui.selected);
            let switching = policy["runtime"] != ui.selected;
            let reserved = setup.active + setup.idle + setup.stopping;
            can_save = !switching || (missing.is_empty() && reserved == 0);
            if missing.is_empty() {
                body = body.child(format!(
                    "{} host(s) ready for {}.",
                    setup.hosts.len(),
                    ui.selected
                ));
            } else {
                body = body.child("Manual setup required. Review these steps on the host.");
                for key in missing {
                    body = body.child(setup.steps.get(&key).cloned().unwrap_or(key));
                }
                let mode = if ui.selected == "kvm" {
                    "kvm"
                } else {
                    "docker"
                };
                body = body.child(format!(
                    "Review python3 admin.py plan {mode} and approve its exact SHA-256 locally before applying. Probe again after setup."
                ));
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
