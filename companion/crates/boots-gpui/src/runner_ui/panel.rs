//! How Settings → Computers looks.

use crate::a11y::{Control, Role};
use super::{BootsApp, Destination, FIELDS, Install, MANUAL_SETUP_CMD, Setup};
use crate::{
    icons::{self, IconName as Icon},
    line_input::labeled_field,
    theme,
    widgets::{
        compact_button, error_notice, panel, primary_button, rail_card, settings_group_title,
        settings_row, toggle_switch,
    },
};
use gpui::{ClipboardItem, Context, Div, FontWeight, Hsla, SharedString, div, prelude::*, px, rgb};
use serde_json::{Value, json};

const DOCKER_GROUP_CMD: &str = "sudo usermod -aG docker $USER && newgrp docker";

fn row() -> Div {
    div().flex().items_center().gap(px(8.))
}

fn column() -> Div {
    div().flex().flex_col().min_w_0().gap(px(10.))
}

fn title(label: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(theme::LABEL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::text_primary())
        .child(label.into())
}

fn divider() -> Div {
    div().flex_shrink_0().h(px(1.)).bg(theme::border_card())
}

fn segments() -> Div {
    row()
        .flex_shrink_0()
        .flex_wrap()
        .gap(px(3.))
        .p(px(3.))
        .rounded_full()
        .bg(theme::surface_recessed())
}

fn segment(
    id: &'static str,
    label: &'static str,
    active: bool,
    accent: Hsla,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .readable(Role::Tab, label)
        .aria_selected(active)
        .rounded_full()
        .px(px(11.))
        .py(px(5.))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if active {
            theme::user_bubble_text()
        } else {
            theme::text_secondary()
        })
        .bg(if active {
            theme::accent_surface(accent)
        } else {
            theme::surface_recessed()
        })
        .child(label)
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
        cx.listener(move |app, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
            app.show_toast("Copied", cx);
        }),
    )
}

fn copy_row(
    id: &'static str,
    label: &'static str,
    value: String,
    show_divider: bool,
    cx: &Context<BootsApp>,
) -> Div {
    row()
        .px(px(12.))
        .py(px(10.))
        .gap(px(12.))
        .when(show_divider, |el| {
            el.border_t_1().border_color(theme::border_card())
        })
        .child(
            column()
                .flex_1()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme::text_muted())
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(theme::text_primary())
                        .child(value.clone()),
                ),
        )
        .child(copy_button(id, "Copy", value, cx))
}

fn runtime_name(mode: &str) -> &'static str {
    if mode == "kvm" { "QEMU/KVM" } else { "Docker" }
}

fn memory(mib: &Value) -> String {
    match mib.as_u64() {
        Some(n) if n % 1024 == 0 => format!("{} GiB", n / 1024),
        _ => format!("{mib} MiB"),
    }
}

fn human_stage(stage: &str) -> &'static str {
    match stage {
        "validating" => "Checking host…",
        "building" => "Downloading base image…",
        "layers" => "Installing packages…",
        "exporting" => "Saving image…",
        "verifying" => "Verifying image…",
        "rechecking" => "Running final checks…",
        _ => "Preparing…",
    }
}

fn disclosure(
    id: &'static str,
    icon: Icon,
    label: &'static str,
    summary: String,
    open: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    row()
        .id(id)
        .button(label)
        .aria_expanded(open)
        .px(px(14.))
        .min_h(px(48.))
        .py(px(10.))
        .gap(px(10.))
        .cursor_pointer()
        .hover(|s| s.bg(theme::surface_card_hover()))
        .on_click(on_click)
        .child(icons::icon(icon, 17., theme::control_icon()))
        .child(title(label))
        .child(
            div()
                .min_w_0()
                .flex_1()
                .text_right()
                .text_size(px(theme::CAPTION))
                .text_color(theme::text_muted())
                .truncate()
                .child(summary),
        )
        .child(icons::chevron(
            Icon::ChevronRight,
            open,
            15.,
            theme::text_secondary(),
        ))
}

fn status(w: &Install) -> (&'static str, Hsla) {
    let green = theme::pr_open_green();
    let blue = theme::unread_blue();
    let amber = rgb(0xffbf67).into();
    match w.phase.as_str() {
        "expired" => ("Expired", amber),
        "failed" => ("Failed", theme::danger_text()),
        "pairing" => ("Waiting", blue),
        _ if !w.online => ("Offline", amber),
        "blocked" => ("Needs setup", amber),
        "review" => ("Building", blue),
        "approved" | "applying" => ("Installing", blue),
        "ready" => ("Ready", green),
        "connecting" => ("Enabling", blue),
        "connected" => ("Connected", green),
        _ => ("Checking", blue),
    }
}

fn status_badge(label: &'static str, color: Hsla) -> Div {
    row()
        .flex_shrink_0()
        .gap(px(6.))
        .rounded_full()
        .px(px(10.))
        .py(px(4.))
        .bg(theme::surface_recessed())
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(div().size(px(6.5)).rounded_full().bg(color))
        .child(label)
}

fn host_icon_tile(color: Hsla) -> Div {
    div()
        .size(px(42.))
        .rounded(theme::radius_lg())
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::surface_recessed())
        .child(icons::icon(Icon::Server, 22., color))
}

fn host_header(w: &Install, source: &str) -> Div {
    let (state, color) = status(w);
    let arch = match w.plan["arch"].as_str() {
        Some("x86_64") => " · x86_64",
        Some("aarch64") => " · ARM64",
        _ => "",
    };
    let host = w.hostname.as_deref().unwrap_or(source);
    let caption = if w.hostname.is_some() {
        format!("{source} · {}{arch}", runtime_name(&w.runtime))
    } else {
        runtime_name(&w.runtime).into()
    };
    row()
        .gap(px(12.))
        .child(host_icon_tile(color))
        .child(
            column()
                .flex_1()
                .gap(px(1.))
                .child(
                    title(host.to_string())
                        .truncate()
                        .text_size(px(15.5))
                        .line_height(px(21.)),
                )
                .child(
                    div()
                        .text_size(px(theme::CAPTION))
                        .text_color(theme::text_secondary())
                        .truncate()
                        .child(caption),
                ),
        )
        .child(status_badge(state, color))
}

fn activity(s: &Setup) -> Div {
    let mut group = row()
        .gap_0()
        .py(px(11.))
        .rounded(theme::radius_md())
        .bg(theme::surface_recessed());
    for (name, icon, value) in [
        ("Active", Icon::Activity, s.active),
        ("Idle", Icon::Moon, s.idle),
        ("Stopping", Icon::PlayerStop, s.stopping),
        ("Queued", Icon::Clock, s.queued),
    ] {
        group = group.child(
            column()
                .flex_1()
                .gap(px(2.))
                .px(px(12.))
                .when(name != "Active", |el| {
                    el.border_l_1().border_color(theme::border_card())
                })
                .child(
                    row()
                        .gap(px(5.))
                        .text_size(px(11.5))
                        .text_color(theme::text_muted())
                        .child(icons::icon(icon, 13., theme::text_muted()))
                        .child(name),
                )
                .child(
                    title(value.to_string())
                        .text_size(px(18.))
                        .line_height(px(23.)),
                ),
        );
    }
    group
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StepState {
    Done,
    Active,
    Waiting,
    Issue,
}

fn setup_steps(w: &Install) -> [(&'static str, StepState, &'static str); 4] {
    let stage = w
        .events
        .last()
        .map(|s| human_stage(s))
        .unwrap_or("Preparing build…");
    match w.phase.as_str() {
        "pairing" => [
            ("Connect host", StepState::Active, "Waiting for host…"),
            ("Check requirements", StepState::Waiting, "Waiting"),
            ("Build environment", StepState::Waiting, "Waiting"),
            ("Enable computers", StepState::Waiting, "Waiting"),
        ],
        "inspecting" => [
            ("Connect host", StepState::Done, "Connected"),
            ("Check requirements", StepState::Active, "Checking…"),
            ("Build environment", StepState::Waiting, "Waiting"),
            ("Enable computers", StepState::Waiting, "Waiting"),
        ],
        "review" | "approved" | "applying" => [
            ("Connect host", StepState::Done, "Connected"),
            ("Check requirements", StepState::Done, "Passed"),
            ("Build environment", StepState::Active, stage),
            ("Enable computers", StepState::Waiting, "Waiting"),
        ],
        "ready" => [
            ("Connect host", StepState::Done, "Connected"),
            ("Check requirements", StepState::Done, "Passed"),
            ("Build environment", StepState::Done, "Ready"),
            ("Enable computers", StepState::Waiting, "Almost done"),
        ],
        "connecting" => [
            ("Connect host", StepState::Done, "Connected"),
            ("Check requirements", StepState::Done, "Passed"),
            ("Build environment", StepState::Done, "Ready"),
            ("Enable computers", StepState::Active, "Turning on…"),
        ],
        "blocked" => [
            ("Connect host", StepState::Done, "Connected"),
            ("Check requirements", StepState::Issue, "Missing setup"),
            ("Build environment", StepState::Waiting, "Waiting"),
            ("Enable computers", StepState::Waiting, "Waiting"),
        ],
        "failed" => [
            ("Connect host", StepState::Done, "Connected"),
            ("Check requirements", StepState::Done, "Checked"),
            ("Build environment", StepState::Issue, "Failed"),
            ("Enable computers", StepState::Waiting, "Waiting"),
        ],
        _ => [
            ("Connect host", StepState::Done, "Connected"),
            ("Check requirements", StepState::Done, "Passed"),
            ("Build environment", StepState::Done, "Ready"),
            ("Enable computers", StepState::Done, "Enabled"),
        ],
    }
}

fn progress_tracker(w: &Install) -> Div {
    let green = theme::pr_open_green();
    let blue = theme::unread_blue();
    let amber = rgb(0xffbf67).into();
    let mut list = column()
        .gap(px(0.))
        .rounded(theme::radius_md())
        .bg(theme::surface_recessed())
        .overflow_hidden();
    for (idx, (label, state, detail)) in setup_steps(w).into_iter().enumerate() {
        let (icon, color) = match state {
            StepState::Done => (Icon::CircleCheck, green),
            StepState::Active => (Icon::Clock, blue),
            StepState::Issue => (Icon::AlertCircle, amber),
            StepState::Waiting => (Icon::Circle, theme::text_faint()),
        };
        list = list.child(
            row()
                .px(px(12.))
                .py(px(9.))
                .gap(px(10.))
                .when(idx > 0, |el| {
                    el.border_t_1().border_color(theme::border_card())
                })
                .child(icons::icon(icon, 16., color))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(theme::CAPTION))
                        .font_weight(if matches!(state, StepState::Active | StepState::Issue) {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if state == StepState::Waiting {
                            theme::text_muted()
                        } else {
                            theme::text_primary()
                        })
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(if state == StepState::Waiting {
                            theme::text_faint()
                        } else {
                            color
                        })
                        .child(detail),
                ),
        );
    }
    list
}

fn info_banner(message: impl Into<SharedString>) -> Div {
    row()
        .px(px(12.))
        .py(px(9.))
        .rounded(theme::radius_md())
        .bg(theme::surface_recessed())
        .border_1()
        .border_color(theme::border_card())
        .text_size(px(theme::CAPTION))
        .text_color(theme::text_secondary())
        .child(icons::icon(Icon::InfoCircle, 16., theme::text_secondary()))
        .child(div().min_w_0().flex_1().child(message.into()))
}

fn notice_message(message: String, is_error: bool) -> Div {
    if is_error {
        error_notice(message)
    } else {
        info_banner(message)
    }
}

fn primary_missing_issues<'a>(
    w: &Install,
    missing: Vec<(&'static str, &'static str)>,
) -> Vec<(&'static str, &'static str, &'static str)> {
    // Collapse cascading checks caused by Docker socket permissions or missing Docker.
    let docker_missing = missing.iter().any(|(k, _)| *k == "docker");
    let kvm_missing = missing
        .iter()
        .any(|(k, _)| matches!(*k, "kvm" | "qemu" | "systemd_user" | "cgroup_v2"));
    missing
        .into_iter()
        .filter(|(k, _)| {
            if docker_missing && matches!(*k, "cgroups" | "image") {
                return false;
            }
            if kvm_missing && *k == "assets_verified" {
                return false;
            }
            true
        })
        .map(|(k, label)| {
            let hint = match k {
                "docker" => "Boots couldn't reach Docker from this Linux account. If Docker is already installed, grant this account access to the docker group and restart the helper.",
                "cgroups" => "Docker needs cgroups v2 CPU, memory, and PID limit support.",
                "image" => "The bot environment image hasn't been built yet. Click Install & set up to build it automatically.",
                "python" => "Install Python 3.11 or newer on the server.",
                "curl" => "Install curl on the server.",
                "unprivileged" => "Run the helper under a regular non-root Linux account.",
                "linux" => "Bot computers require a Linux host.",
                "kvm" => "QEMU/KVM needs x86_64 Linux with /dev/kvm access (nested virtualization enabled).",
                "qemu" => "Install qemu-system-x86 7.2 or newer.",
                "systemd_user" => "Enable systemd --user for this Linux account.",
                "cgroup_v2" => "Delegate CPU, memory, and PID controllers in cgroups v2.",
                "assets_verified" => "The VM disk image hasn't been built yet.",
                "browser_sandbox" => "Chromium's sandbox check failed. Check Linux user namespaces and AppArmor.",
                _ => "Check this requirement on the server.",
            };
            let _ = w;
            (k, label, hint)
        })
        .collect()
}

impl BootsApp {
    pub(crate) fn runner_panel(&self, accent: Hsla, cx: &Context<Self>) -> Div {
        let ui = &self.runner_ui;
        let mut body = column()
            .flex_shrink_0()
            .pt(px(4.))
            .gap(px(0.))
            .text_size(px(theme::CAPTION))
            .line_height(px(18.))
            .text_color(theme::text_secondary());
        if !self.admin() {
            return body
                .pt(px(12.))
                .child("Only administrators can manage computers.");
        }

        // Top subtitle row matching Boots settings density
        body = body.child(
            row()
                .px(px(14.))
                .pb(px(4.))
                .justify_between()
                .child(
                    div()
                        .flex_1()
                        .child("Give each private bot its own isolated Linux computer."),
                )
                .child(compact_button(
                    "computers-refresh",
                    if ui.busy { "Checking…" } else { "Refresh" },
                    None,
                    !ui.busy && !ui.installing,
                    cx.listener(|app, _, _, cx| app.open_computers(cx)),
                )),
        );

        body = body.child(settings_group_title("Host"));
        if let Some(w) = &ui.install {
            body = body.child(self.host_view(w, accent, cx));
        } else if ui.installing && ui.message.is_empty() {
            body = body.child(
                panel()
                    .p(px(14.))
                    .child(row().child(icons::icon(Icon::Clock, 16., theme::unread_blue())).child("Checking host status…")),
            );
        } else {
            body = body.child(self.host_picker(accent, cx));
        }

        if !ui.install.as_ref().is_some_and(|w| w.phase == "connected")
            && let Some(s) = &ui.setup
            && (!s.hosts.is_empty() || s.active + s.idle + s.stopping + s.queued > 0)
        {
            body = body.child(div().pt(px(10.)).child(activity(s)));
        }

        if !ui.message.is_empty() {
            body = body.child(
                div()
                    .pt(px(10.))
                    .child(notice_message(ui.message.clone(), ui.message_is_error)),
            );
        }

        if let Some(policy) = &ui.policy {
            let mut behavior_rows: Vec<gpui::AnyElement> = vec![];
            if let Some(mode) = policy["display_mode"].as_str() {
                behavior_rows.push(self.display_row(mode, accent, cx));
            }
            if policy["runtime"] == "docker"
                && let Some(web) = policy["web"].as_bool()
            {
                let unavailable = ui.install.as_ref().is_some_and(|w| {
                    w.phase == "connected" && (!w.interactive || w.browser_sandbox != Some(true))
                });
                let subtitle = if unavailable {
                    "Offline until Chromium’s sandbox check passes."
                } else {
                    "Let private bots reach public HTTPS sites. Stop computers before changing."
                };
                behavior_rows.push(settings_row(
                    "Web access",
                    Some(subtitle),
                    !behavior_rows.is_empty(),
                    toggle_switch(
                        "web-toggle",
                        "Web access",
                        web && !unavailable,
                        accent,
                        cx.listener(move |app, _, _, cx| {
                            if !app.runner_ui.busy && (web || !unavailable) {
                                app.save_computer_option("web", json!(!web), cx)
                            }
                        }),
                    )
                    .into_any_element(),
                ));
            }
            if policy["runtime"] == "docker"
                && let Some(enabled) = policy["vault_env"].as_bool()
            {
                let outdated = ui
                    .install
                    .as_ref()
                    .is_some_and(|host| host.phase == "connected" && !host.vault_env);
                let subtitle = if outdated {
                    "Rebuild the worker image and reconnect to use Vault connections."
                } else {
                    "Allow approved HTTPS and PostgreSQL credentials inside bot computers."
                };
                behavior_rows.push(settings_row(
                    "Vault connections",
                    Some(subtitle),
                    !behavior_rows.is_empty(),
                    toggle_switch(
                        "vault-env-toggle",
                        "Vault connections",
                        enabled,
                        accent,
                        cx.listener(move |app, _, _, cx| {
                            if !app.runner_ui.busy {
                                app.save_computer_option("vault_env", json!(!enabled), cx)
                            }
                        }),
                    )
                    .into_any_element(),
                ));
            }
            if !behavior_rows.is_empty() {
                body = body
                    .child(settings_group_title("Behavior"))
                    .child(rail_card(behavior_rows));
            }

            let vm = &policy["vm"];
            let summary = format!(
                "{} vCPU · {} RAM · {} disk",
                vm["vcpu"],
                memory(&vm["ram_mib"]),
                memory(&vm["disk_mib"])
            );
            body = body.child(settings_group_title("Limits")).child(
                panel()
                    .child(disclosure(
                        "computer-limits",
                        Icon::AdjustmentsHorizontal,
                        "Resource limits",
                        summary,
                        ui.advanced,
                        cx.listener(|app, _, _, cx| {
                            app.runner_ui.advanced = !app.runner_ui.advanced;
                            cx.notify();
                        }),
                    ))
                    .when(ui.advanced, |el| {
                        el.child(divider()).child(self.limits(policy, accent, cx))
                    }),
            );
        }
        body
    }

    fn display_row(&self, mode: &str, accent: Hsla, cx: &Context<Self>) -> gpui::AnyElement {
        let ui = &self.runner_ui;
        let mut tabs = segments();
        for (value, label) in [
            ("headless", "Headless"),
            ("on_demand", "On demand"),
            ("desktop", "Desktop"),
        ] {
            let active = mode == value;
            tabs = tabs.child(segment(value, label, active, accent).when(
                !active && !ui.busy,
                |el| {
                    el.control(Role::Tab, label).cursor_pointer()
                        .hover(|s| {
                            s.bg(theme::hover_strong())
                                .text_color(theme::text_primary())
                        })
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.save_computer_option("display_mode", json!(value), cx)
                        }))
                },
            ));
        }
        let detail = match mode {
            "headless" => "Terminal and Python only. No graphical desktop.",
            "desktop" => "Starts Xfce on wake. Bots can view and control it on request.",
            _ => "Starts the desktop only when you open it.",
        };
        settings_row("Display mode", Some(detail), false, tabs.into_any_element())
    }

    fn runtime_picker(&self, accent: Hsla, cx: &Context<Self>) -> Div {
        let ui = &self.runner_ui;
        let active_key = if ui.selected == "kvm" {
            "kvm"
        } else {
            "docker"
        };
        let mut tabs = segments();
        for key in ["docker", "kvm"] {
            let active = active_key == key;
            tabs = tabs.child(segment(
                if key == "kvm" {
                    "runtime-kvm"
                } else {
                    "runtime-docker"
                },
                runtime_name(key),
                active,
                accent,
            )
            .when(!active && !ui.busy && !ui.installing && ui.install.is_none(), |el| {
                el.control(Role::Tab, runtime_name(key)).cursor_pointer()
                    .hover(|s| {
                        s.bg(theme::hover_strong())
                            .text_color(theme::text_primary())
                    })
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.runner_ui.selected = key.into();
                        app.runner_ui.clear_message();
                        cx.notify();
                    }))
            }));
        }
        tabs
    }

    fn host_picker(&self, accent: Hsla, cx: &Context<Self>) -> Div {
        let ui = &self.runner_ui;
        let selected = ui.destination.unwrap_or(Destination::Linux);
        let enabled = !ui.installing && !ui.busy;
        let mut card = panel();
        let mut main = column().p(px(14.)).gap(px(14.));

        if self.supports_lima() {
            let mut locations = row().gap(px(8.));
            for (dest, icon, label, subtitle) in [
                (
                    Destination::Linux,
                    Icon::Server,
                    "Linux server",
                    "VPS or home server",
                ),
                (
                    Destination::Local,
                    Icon::DeviceDesktop,
                    "This Mac",
                    "Local VM with Lima",
                ),
            ] {
                let active = dest == selected;
                locations = locations.child(
                    row()
                        .id(label)
                    .readable(Role::RadioButton, label)
                    .aria_selected(active)
                        .flex_1()
                        .min_w_0()
                        .rounded(theme::radius_lg())
                        .px(px(12.))
                        .py(px(11.))
                        .gap(px(10.))
                        .border_1()
                        .border_color(if active {
                            theme::border_focus()
                        } else {
                            theme::border_card()
                        })
                        .bg(if active {
                            theme::surface_card_hover()
                        } else {
                            theme::surface_recessed()
                        })
                        .when(enabled, |s| {
                            s.control(Role::RadioButton, label).cursor_pointer()
                                .hover(|h| h.bg(theme::hover_strong()))
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.runner_ui.destination = Some(dest);
                                    app.runner_ui.clear_message();
                                    cx.notify();
                                }))
                        })
                        .child(icons::icon(icon, 20., theme::control_icon()))
                        .child(
                            column()
                                .gap(px(1.))
                                .flex_1()
                                .child(title(label))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(theme::text_muted())
                                        .truncate()
                                        .child(subtitle),
                                ),
                        )
                        .child(icons::icon(
                            if active {
                                Icon::CircleCheck
                            } else {
                                Icon::Circle
                            },
                            17.,
                            if active {
                                theme::pr_open_green()
                            } else {
                                theme::text_faint()
                            },
                        )),
                );
            }
            main = main.child(locations);
        }

        if selected == Destination::Local {
            let (summary, cta, blocked) = match ui.lab_state.as_str() {
                "running" => (
                    "Local VM is ready. Connect it in one click and turn on bot computers.",
                    "Install & set up",
                    false,
                ),
                "stopped" => (
                    "Local VM is installed and paused. Boots will start it, build if needed, and turn on computers.",
                    "Install & set up",
                    false,
                ),
                "absent" => (
                    "Creates a private Debian VM with Docker (4 CPUs, 6 GiB RAM, up to 30 GiB disk) and sets up everything automatically.",
                    "Install & set up",
                    false,
                ),
                "missing" => (
                    "Install Lima with Homebrew first, or switch to Linux server above.",
                    "Install & set up",
                    true,
                ),
                "incompatible" => (
                    "boots-lab needs ARM64 with no shared folders. Switch to Linux server to use another host.",
                    "Install & set up",
                    true,
                ),
                "" => ("Checking for a local VM…", "Checking…", true),
                _ => (
                    "Lima is unavailable. Check boots-lab and refresh.",
                    "Install & set up",
                    true,
                ),
            };
            main = main
                .child(div().text_size(px(theme::CAPTION)).child(summary))
                .child(primary_button(
                    cta,
                    accent,
                    enabled && !blocked,
                    cx.listener(|app, _, _, cx| app.start_lab(cx)),
                ));
            return card.child(main);
        }

        let mode = if ui.selected == "kvm" {
            "kvm"
        } else {
            "docker"
        };
        let Some(origin) = self.origin() else {
            return card.child(
                main.child("Connect Boots to an HTTPS server to set up a Linux host."),
            );
        };
        let manual = origin.starts_with("https://");

        if !self.supports_lima() {
            main = main.child(
                row()
                    .gap(px(12.))
                    .child(host_icon_tile(theme::text_muted()))
                    .child(
                        column()
                            .flex_1()
                            .gap(px(1.))
                            .child(title("Linux server").text_size(px(15.5)))
                            .child(
                                div()
                                    .text_size(px(theme::CAPTION))
                                    .text_color(theme::text_secondary())
                                    .child("One-click install, check, and enable over SSH"),
                            ),
                    )
                    .child(status_badge("Not set up", theme::text_muted())),
            );
        }

        main = main.child(
            row()
                .justify_between()
                .child(
                    column()
                        .gap(px(1.))
                        .child(title("Runtime"))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(theme::text_muted())
                                .child(if mode == "kvm" {
                                    "Requires x86_64 Linux with KVM and QEMU 7.2+."
                                } else {
                                    "Recommended. Uses isolated Docker containers."
                                }),
                        ),
                )
                .child(self.runtime_picker(accent, cx)),
        );

        if cfg!(unix)
            && let Some(input) = &ui.ssh
        {
            main = main.child(
                column()
                    .gap(px(6.))
                    .child(labeled_field("SSH host", input.clone()))
                    .child(
                        div()
                            .pl(px(14.))
                            .text_size(px(12.))
                            .text_color(theme::text_muted())
                            .child(
                                "Uses your SSH key with a non-root account and Python 3.11+. Boots installs, builds, and enables automatically — keep this app open while bots run.",
                            ),
                    ),
            );
            main = main.child(primary_button(
                if ui.installing {
                    "Installing…"
                } else {
                    "Install & set up"
                },
                accent,
                enabled,
                cx.listener(|app, _, _, cx| {
                    let host = app
                        .runner_ui
                        .ssh
                        .as_ref()
                        .unwrap()
                        .read(cx)
                        .content
                        .trim()
                        .to_owned();
                    app.start_host(Some(host), super::AutoSetup::BuildAndEnable, cx)
                }),
            ));
        } else if !manual {
            return card.child(
                main.child("Connect Boots to an HTTPS server to pair a Linux host."),
            );
        }

        card = card.child(main);

        if manual {
            card = card.child(divider()).child(disclosure(
                "manual-setup-toggle",
                Icon::Terminal2,
                "Set up directly on the server",
                "Keeps running without this app".into(),
                ui.manual_open,
                cx.listener(|app, _, _, cx| {
                    app.runner_ui.manual_open = !app.runner_ui.manual_open;
                    cx.notify();
                }),
            ));
            if ui.manual_open {
                card = card.child(
                    column()
                        .px(px(14.))
                        .pb(px(14.))
                        .pt(px(2.))
                        .gap(px(10.))
                        .child(
                            div()
                                .text_size(px(theme::CAPTION))
                                .text_color(theme::text_secondary())
                                .child("Use this if you don't want to keep the desktop app open or don't have SSH keys configured. Boots generates a one-time pairing code and finishes setup automatically once the helper connects."),
                        )
                        .child(row().justify_end().child(compact_button(
                            "pair-manual",
                            "Start manual pairing",
                            Some(accent),
                            enabled,
                            cx.listener(move |app, _, _, cx| app.start_manual_pairing(mode, cx)),
                        ))),
                );
            }
        }

        card
    }

    fn host_view(&self, w: &Install, accent: Hsla, cx: &Context<Self>) -> Div {
        let ui = &self.runner_ui;
        let enabled = !ui.installing && !ui.busy;
        let managed = ui.helper.is_some();
        let source = if managed && ui.destination == Some(Destination::Local) {
            "This Mac · Local VM"
        } else if managed {
            "Linux server · SSH"
        } else {
            "Linux server"
        };
        let matches = ui
            .policy
            .as_ref()
            .is_some_and(|p| p["runtime"] == w.runtime);
        let occupied = ui
            .setup
            .as_ref()
            .is_some_and(|s| s.active + s.idle + s.stopping > 0);
        let must_stop = occupied && w.online && matches!(w.phase.as_str(), "connected" | "review");

        let mut main = column()
            .p(px(14.))
            .gap(px(12.))
            .child(host_header(w, source));

        let in_progress = matches!(
            w.phase.as_str(),
            "pairing" | "inspecting" | "review" | "approved" | "applying" | "connecting"
        );
        let auto_active = ui.auto_setup.as_ref().is_some_and(|(id, _)| id == &w.id);

        if in_progress && w.online || (w.phase == "pairing" && !managed) {
            main = main.child(progress_tracker(w));
        }

        // Manual pairing instructions — clear, copy-pasteable, works from any directory
        if w.phase == "pairing" && !managed {
            if let Some(origin) = self.origin().filter(|v| v.starts_with("https://"))
                && let Some(code) = w.code.clone()
            {
                main = main
                    .child(
                        div()
                            .text_size(px(theme::CAPTION))
                            .text_color(theme::text_secondary())
                            .child("Run this command on your Linux server under a non-root account with Python 3.11+ and Docker access, then paste the server address and code when prompted. Keep it running (for example in tmux or screen)."),
                    )
                    .child(
                        column()
                            .gap(px(0.))
                            .bg(theme::surface_recessed())
                            .rounded(theme::radius_md())
                            .border_1()
                            .border_color(theme::border_card())
                            .overflow_hidden()
                            .child(copy_row(
                                "copy-worker",
                                "1. Command",
                                MANUAL_SETUP_CMD.into(),
                                false,
                                cx,
                            ))
                            .child(copy_row("copy-origin", "2. Server address", origin, true, cx))
                            .child(copy_row("copy-pair", "3. Pairing code (5 min)", code, true, cx)),
                    );
            } else {
                main = main.child(error_notice(
                    "Pairing code unavailable. Cancel and start a new setup to get a fresh code.",
                ));
            }
        } else if w.phase == "connected" {
            if let Some(setup) = &ui.setup {
                main = main.child(activity(setup));
            }
            if !w.terminal {
                main = main.child(error_notice(
                    "Reconnect with an updated helper to enable Linux commands in private chats.",
                ));
            } else if w.runtime == "docker" && w.browser_sandbox == Some(false) {
                main = main.child(error_notice(
                    "Chromium’s sandbox check failed. Check Linux user namespaces and AppArmor, then reconnect.",
                ));
            } else if w.runtime == "docker" && w.browser_sandbox.is_none() {
                main = main.child(info_banner(
                    "Rebuild the worker image to verify Chromium’s sandbox for web access.",
                ));
            } else {
                main = main.child(info_banner(if managed {
                    "Ready for private bots. Keep Boots open while their computers run."
                } else {
                    "Ready for private bots. Keep the Linux helper running on your server."
                }));
            }
        } else if w.phase == "expired" {
            main = main.child(error_notice(
                "This setup expired. Close it and click Install & set up again.",
            ));
        } else if w.phase == "failed" {
            main = main.child(error_notice(
                "Setup failed. Check disk space, Docker access, and permissions, then retry.",
            ));
        } else if w.phase == "blocked" {
            let (_, missing) = checks(w);
            let issues = primary_missing_issues(w, missing);
            main = main.child(error_notice(
                if issues.iter().any(|(k, _, _)| *k == "docker") {
                    "Docker isn't accessible from this Linux account yet."
                } else {
                    "Some requirements are missing on this host before setup can finish."
                },
            ));
            for (key, name, hint) in issues {
                main = main.child(
                    column()
                        .p(px(12.))
                        .gap(px(6.))
                        .rounded(theme::radius_md())
                        .bg(theme::surface_recessed())
                        .border_1()
                        .border_color(theme::border_card())
                        .child(
                            row()
                                .child(icons::icon(Icon::AlertCircle, 16., rgb(0xffbf67).into()))
                                .child(title(name)),
                        )
                        .child(
                            div()
                                .text_size(px(theme::CAPTION))
                                .text_color(theme::text_secondary())
                                .child(hint),
                        )
                        .when(key == "docker", |el| {
                            el.child(copy_row(
                                "copy-docker-group",
                                "If Docker is already installed",
                                DOCKER_GROUP_CMD.into(),
                                false,
                                cx,
                            ))
                        }),
                );
            }
        } else if !w.online && !matches!(w.phase.as_str(), "pairing") {
            main = main.child(error_notice(
                "The host stopped reporting. Check its connection, then refresh or reconnect.",
            ));
        } else if w.phase == "ready" && !auto_active {
            main = main.child(info_banner(if matches {
                "Environment is ready. Click Enable computers to finish."
            } else {
                "Environment is ready. Save the matching runtime in Resource limits or click Enable computers."
            }));
        } else if w.phase == "review" && !auto_active {
            main = main.child(info_banner(if must_stop {
                "Stop all running bot computers before rebuilding."
            } else {
                "Ready to build the bot environment image."
            }));
        }

        // Primary & secondary actions
        if !matches!(w.phase.as_str(), "approved" | "applying") {
            let mut actions = row().flex_wrap().justify_end().gap(px(8.));
            if must_stop {
                actions = actions.child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(theme::text_muted())
                        .child("Stop all computers before continuing."),
                );
            }
            if w.online && matches!(w.phase.as_str(), "blocked" | "failed") {
                let id = w.id.clone();
                actions = actions.child(compact_button(
                    "retry-plan",
                    "Retry checks",
                    Some(accent),
                    enabled,
                    cx.listener(move |app, _, _, cx| {
                        app.install_action(Some(json!({"action":"retry","id":id})), cx)
                    }),
                ));
            }
            if w.phase == "ready" && w.online && !auto_active {
                let id = w.id.clone();
                let runtime = w.runtime.clone();
                actions = actions.child(compact_button(
                    "enable-computers",
                    "Enable computers",
                    Some(accent),
                    enabled,
                    cx.listener(move |app, _, _, cx| {
                        if matches {
                            app.install_action(Some(json!({"action":"connect","id":id})), cx)
                        } else {
                            app.finish_enable(id.clone(), runtime.clone(), cx)
                        }
                    }),
                ));
            }
            if let Some(request) = w.approval()
                && !auto_active
            {
                let id = w.id.clone();
                actions = actions.child(compact_button(
                    "approve-build",
                    "Build & enable",
                    Some(accent),
                    enabled && !must_stop,
                    cx.listener(move |app, _, _, cx| {
                        app.runner_ui.auto_setup =
                            Some((id.clone(), super::AutoSetup::BuildAndEnable));
                        app.runner_ui.auto_approved = Some(id.clone());
                        app.install_action(Some(request.clone()), cx)
                    }),
                ));
            }
            let id = w.id.clone();
            let label = match w.phase.as_str() {
                "connected" => "Disconnect",
                "failed" | "expired" => "Close",
                _ => "Cancel",
            };
            actions = actions.child(compact_button(
                "close-setup",
                label,
                None,
                enabled && !(must_stop && w.phase == "connected"),
                cx.listener(move |app, _, _, cx| {
                    app.install_action(Some(json!({"action":"close","id":id})), cx)
                }),
            ));
            main = main.child(actions);
        }

        let mut body = panel().child(main);

        // Collapsible Technical details (host checks, build plan, SHA-256)
        if w.probe.is_object() || w.plan.is_object() {
            let (available, missing) = checks(w);
            let summary = if w.probe.is_object() {
                if missing.is_empty() {
                    format!("{} checks passed", available.len())
                } else {
                    format!("{} missing", missing.len())
                }
            } else {
                "Plan & checks".into()
            };
            body = body.child(divider()).child(disclosure(
                "host-checks",
                Icon::ShieldCheck,
                "Technical details",
                summary,
                ui.diagnostics,
                cx.listener(|app, _, _, cx| {
                    app.runner_ui.diagnostics = !app.runner_ui.diagnostics;
                    cx.notify();
                }),
            ));
            if ui.diagnostics {
                let mut detail = column().px(px(14.)).pb(px(14.)).pt(px(4.)).gap(px(10.));
                if !available.is_empty() {
                    detail = detail.child(
                        row()
                            .items_start()
                            .child(icons::icon(Icon::CircleCheck, 16., theme::pr_open_green()))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(12.))
                                    .text_color(theme::text_secondary())
                                    .child(available.join(" · ")),
                            ),
                    );
                }
                if !missing.is_empty() {
                    let missing_names: Vec<&str> = missing.iter().map(|(_, n)| *n).collect();
                    detail = detail.child(
                        row()
                            .items_start()
                            .child(icons::icon(Icon::AlertCircle, 16., rgb(0xffbf67).into()))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(12.))
                                    .text_color(theme::text_secondary())
                                    .child(format!("Missing: {}", missing_names.join(" · "))),
                            ),
                    );
                }
                if let Some(hash) = w.plan["approval"].as_str() {
                    detail = detail.child(copy_row(
                        "copy-plan",
                        "Build plan SHA-256",
                        hash.to_string(),
                        false,
                        cx,
                    ));
                }
                if w.plan.is_object() {
                    detail = detail.child(
                        row()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(copy_button(
                                "copy-plan-json",
                                "Copy full plan",
                                serde_json::to_string_pretty(&w.plan).unwrap_or_default(),
                                cx,
                            ))
                            .when(w.phase == "blocked", |el| {
                                let cmd = if w.runtime == "kvm" {
                                    "apt-get -s install python3 curl docker.io qemu-system-x86 systemd"
                                } else {
                                    "apt-get -s install python3 curl docker.io"
                                };
                                el.child(copy_button(
                                    "copy-package-check",
                                    "Copy Debian install check",
                                    cmd.into(),
                                    cx,
                                ))
                            }),
                    );
                }
                body = body.child(detail);
            }
        }
        body
    }

    fn limits(&self, policy: &Value, accent: Hsla, cx: &Context<Self>) -> Div {
        let ui = &self.runner_ui;
        let mut body = column().p(px(14.)).gap(px(12.));
        if ui.install.is_none() && ui.destination == Some(Destination::Local) {
            body = body.child(
                row()
                    .flex_wrap()
                    .justify_between()
                    .child(title("Server runtime"))
                    .child(self.runtime_picker(accent, cx)),
            );
        } else {
            body = body.child(title(format!(
                "{} · Per computer",
                runtime_name(&ui.selected)
            )));
        }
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
                    "Connected runner · {name} · {} · {}",
                    host.owner.chars().take(8).collect::<String>(),
                    if host.missing.get(&ui.selected).is_some_and(Vec::is_empty) {
                        "Ready"
                    } else {
                        "Unavailable"
                    }
                ));
            }
            if switching && !missing.is_empty() {
                body = body.child(if setup.hosts.is_empty() {
                    "Connect a host that supports this runtime before switching."
                } else {
                    "Every connected runner must support the selected runtime before switching."
                });
            }
            if switching && reserved > 0 {
                body = body.child("Wait for all computers to stop before switching.")
            }
        }
        for (row_idx, fields) in ui.fields.chunks(3).enumerate() {
            if row_idx == 1 {
                body = body
                    .child(divider())
                    .child(title("Host capacity and reserves"));
            }
            let mut line = div().flex().w_full().gap(px(8.));
            for (col, input) in fields.iter().enumerate() {
                line = line.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(labeled_field(FIELDS[row_idx * 3 + col].1, input.clone())),
                );
            }
            body = body.child(line);
        }
        let overrides = policy["overrides"].as_object().map_or(0, |map| map.len());
        body.child(
            row()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme::text_muted())
                        .child(if overrides == 0 {
                            "Applies to all private bots".to_owned()
                        } else {
                            format!("{overrides} bot overrides preserved")
                        }),
                )
                .child(compact_button(
                    "runner-save",
                    "Save limits",
                    Some(accent),
                    can_save && !ui.busy && !ui.installing,
                    cx.listener(|app, _, _, cx| app.update_runners(true, cx)),
                )),
        )
    }
}

fn checks(w: &Install) -> (Vec<&'static str>, Vec<(&'static str, &'static str)>) {
    if !w.probe.is_object() {
        return (vec![], vec![]);
    }
    let mut present = vec![];
    let mut missing = vec![];
    let kvm = w.runtime == "kvm";
    let items = [
        ("linux", "Linux", true),
        ("python", "Python 3.11+", true),
        ("unprivileged", "Non-root account", true),
        ("curl", "curl", true),
        ("docker", "Docker 24+", !kvm),
        ("cgroups", "Docker limits", !kvm),
        ("image", "Worker image", !kvm),
        ("kvm", "KVM API 12", kvm),
        ("qemu", "QEMU 7.2+", kvm),
        ("systemd_user", "systemd user", kvm),
        ("cgroup_v2", "cgroups v2", kvm),
        ("assets_verified", "Verified VM assets", kvm),
    ];
    for (key, label, required) in items {
        if !required {
            continue;
        }
        if w.probe[key] == true {
            present.push(label)
        } else {
            missing.push((key, label))
        }
    }
    if !kvm && w.phase == "connected" {
        if w.browser_sandbox == Some(true) {
            present.push("Chromium sandbox")
        } else {
            missing.push(("browser_sandbox", "Chromium sandbox"))
        }
    }
    (present, missing)
}

#[test]
fn host_checks_follow_the_selected_linux_runtime() {
    let mut w:Install=serde_json::from_value(json!({
        "id":"test","phase":"ready","online":true,"runtime":"docker","plan":null,"events":[],"expires":0,
        "probe":{"linux":true,"python":true,"unprivileged":true,"curl":true,"docker":true,"cgroups":true,"image":true}
    })).unwrap();
    assert!(checks(&w).1.is_empty());
    w.phase = "connected".into();
    assert_eq!(checks(&w).1[0].0, "browser_sandbox");
    w.browser_sandbox = Some(false);
    assert_eq!(checks(&w).1[0].0, "browser_sandbox");
    w.browser_sandbox = Some(true);
    assert!(checks(&w).0.contains(&"Chromium sandbox"));
    assert!(checks(&w).1.is_empty());
    w.runtime = "kvm".into();
    let missing = checks(&w).1;
    assert_eq!(
        missing.iter().map(|(key, _)| *key).collect::<Vec<_>>(),
        [
            "kvm",
            "qemu",
            "systemd_user",
            "cgroup_v2",
            "assets_verified"
        ]
    );
    for (key, _) in missing {
        w.probe[key] = json!(true);
    }
    w.probe["docker"] = json!(false);
    assert!(checks(&w).1.is_empty());
    w.online = false;
    assert_eq!(status(&w).0, "Offline");
}

#[test]
fn missing_docker_collapses_cascading_checks() {
    let w: Install = serde_json::from_value(json!({
        "id":"test","phase":"blocked","online":true,"runtime":"docker","plan":null,"events":[],"expires":0,
        "probe":{"linux":true,"python":true,"unprivileged":true,"curl":true,"docker":false,"cgroups":false,"image":false}
    }))
    .unwrap();
    let (_, missing) = checks(&w);
    let primary = primary_missing_issues(&w, missing);
    assert_eq!(primary.len(), 1);
    assert_eq!(primary[0].0, "docker");
}
