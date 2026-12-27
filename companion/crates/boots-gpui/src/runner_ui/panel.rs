use super::{BOOTSTRAP, BootsApp, Destination, FIELDS, Install, Setup};
use crate::{
    icons::{self, IconName as Icon},
    line_input::labeled_field,
    theme,
    widgets::{compact_button, panel},
};
use gpui::{ClipboardItem, Context, Div, FontWeight, Hsla, SharedString, div, prelude::*, px, rgb};
use serde_json::{Value, json};

fn row() -> Div {
    div().flex().items_center().gap(px(8.))
}

fn segments() -> Div {
    row()
        .flex_wrap()
        .gap(px(4.))
        .p(px(4.))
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
        .rounded_full()
        .px(px(13.))
        .py(px(6.))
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

fn column() -> Div {
    div().flex().flex_col().min_w_0().gap(px(10.))
}

fn title(label: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme::text_primary())
        .child(label.into())
}

fn divider() -> Div {
    div().flex_shrink_0().h(px(1.)).bg(theme::border_subtle())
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

fn runtime_name(mode: &str) -> &'static str {
    if mode == "kvm" { "QEMU/KVM" } else { "Docker" }
}

fn memory(mib: &Value) -> String {
    match mib.as_u64() {
        Some(n) if n % 1024 == 0 => format!("{} GiB", n / 1024),
        _ => format!("{mib} MiB"),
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
        .px(px(16.))
        .py(px(14.))
        .gap(px(12.))
        .cursor_pointer()
        .hover(|s| s.bg(theme::surface_card_hover()))
        .on_click(on_click)
        .child(icons::icon(icon, 18., theme::control_icon()))
        .child(title(label))
        .child(
            div()
                .min_w_0()
                .flex_1()
                .text_right()
                .truncate()
                .child(summary),
        )
        .child(icons::chevron(
            Icon::ChevronRight,
            open,
            16.,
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
        "pairing" => ("Pairing", blue),
        _ if !w.online => ("Offline", amber),
        "blocked" => ("Needs attention", amber),
        "review" => ("Review build", amber),
        "approved" | "applying" => ("Building", blue),
        "ready" => ("Ready", green),
        "connecting" => ("Connecting", blue),
        "connected" => ("Connected", green),
        _ => ("Checking", blue),
    }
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
        .gap(px(14.))
        .child(
            div()
                .size(px(48.))
                .rounded(px(14.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme::surface_recessed())
                .child(icons::icon(Icon::Server, 27., color)),
        )
        .child(
            column()
                .flex_1()
                .gap(px(2.))
                .child(
                    title(host.to_string())
                        .truncate()
                        .text_size(px(17.))
                        .line_height(px(23.)),
                )
                .child(div().truncate().child(caption)),
        )
        .child(
            row()
                .flex_shrink_0()
                .rounded_full()
                .px(px(11.))
                .py(px(4.))
                .bg(theme::surface_recessed())
                .text_color(color)
                .child(div().size(px(7.)).rounded_full().bg(color))
                .child(state),
        )
}

fn activity(s: &Setup) -> Div {
    let mut group = row()
        .gap_0()
        .py(px(12.))
        .rounded(px(12.))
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
                .gap(px(3.))
                .px(px(14.))
                .when(name != "Active", |el| {
                    el.border_l_1().border_color(theme::border_card())
                })
                .child(
                    row()
                        .gap(px(5.))
                        .text_size(px(12.))
                        .child(icons::icon(icon, 14., theme::text_secondary()))
                        .child(name),
                )
                .child(
                    title(value.to_string())
                        .text_size(px(19.))
                        .line_height(px(24.)),
                ),
        );
    }
    group
}

impl BootsApp {
    pub(crate) fn runner_panel(&self, accent: Hsla, cx: &Context<Self>) -> Div {
        let ui = &self.runner_ui;
        let mut body = column()
            .flex_shrink_0()
            .pt(px(12.))
            .gap(px(12.))
            .text_size(px(13.))
            .line_height(px(19.))
            .text_color(theme::text_secondary());
        if !self.admin() {
            return body.child("Only administrators can manage computers.");
        }
        body = body.child(
            row()
                .pl(px(14.))
                .pr(px(6.))
                .justify_between()
                .child(div().flex_1().child("Choose a host for your private bots."))
                .child(compact_button(
                    "computers-refresh",
                    if ui.busy { "Checking…" } else { "Refresh" },
                    None,
                    !ui.busy && !ui.installing,
                    cx.listener(|app, _, _, cx| app.open_computers(cx)),
                )),
        );
        if let Some(w) = &ui.install {
            body = body.child(self.host_view(w, accent, cx));
        } else if ui.installing && ui.message.is_empty() {
            body = body.child(panel().p(px(18.)).child("Checking the current host…"));
        } else {
            body = body.child(self.host_picker(accent, cx));
        }
        if !ui.install.as_ref().is_some_and(|w| w.phase == "connected")
            && let Some(s) = &ui.setup
            && (!s.hosts.is_empty() || s.active + s.idle + s.stopping + s.queued > 0)
        {
            body = body.child(activity(s));
        }
        if !ui.message.is_empty() {
            body = body.child(
                row()
                    .px(px(12.))
                    .child(icons::icon(Icon::InfoCircle, 16., theme::text_secondary()))
                    .child(div().flex_1().child(ui.message.clone())),
            );
        }
        if let Some(policy) = &ui.policy {
            if let Some(mode) = policy["display_mode"].as_str() {
                body = body.child(self.display_picker(mode, accent, cx));
            }
            if policy["runtime"] == "docker"
                && let Some(web) = policy["web"].as_bool()
            {
                let unavailable = ui.install.as_ref().is_some_and(|w| {
                    w.phase == "connected" && (!w.interactive || w.browser_sandbox != Some(true))
                });
                let mut options = segments();
                for (enabled, label) in [(false, "Offline"), (true, "Public HTTPS")] {
                    options = options.child(
                        segment(
                            if enabled { "web-true" } else { "web-false" },
                            label,
                            (web && !unavailable) == enabled,
                            accent,
                        )
                        .when(
                            !ui.busy && enabled != web && (!enabled || !unavailable),
                            |el| {
                                el.cursor_pointer()
                                    .hover(|s| {
                                        s.bg(theme::hover_strong())
                                            .text_color(theme::text_primary())
                                    })
                                    .on_click(cx.listener(move |app, _, _, cx| {
                                        app.save_computer_option("web", json!(enabled), cx)
                                    }))
                            },
                        ),
                    );
                }
                body=body.child(panel().p(px(16.)).gap(px(8.))
                    .child(row().flex_wrap().justify_between()
                        .child(row().child(icons::icon(Icon::World,18.,theme::control_icon())).child(title("Web access")))
                        .child(options))
                    .child(if unavailable {"Offline until the Linux helper verifies Chromium’s sandbox."}
                        else {"Applies to Chromium and terminal commands for all private bots."})
                    .child(div().text_size(px(12.)).text_color(theme::text_muted())
                        .child("Stop computers before switching. Keep personal accounts and secrets out of the guest.")));
            }
            if policy["runtime"] == "docker"
                && let Some(enabled) = policy["vault_env"].as_bool()
            {
                let outdated = ui
                    .install
                    .as_ref()
                    .is_some_and(|host| host.phase == "connected" && !host.vault_env);
                let mut options = segments();
                for (value, label) in [(false, "Off"), (true, "On")] {
                    options = options.child(
                        segment(
                            if value {
                                "vault-env-on"
                            } else {
                                "vault-env-off"
                            },
                            label,
                            enabled == value,
                            accent,
                        )
                        .when(!ui.busy && enabled != value, |el| {
                            el.cursor_pointer()
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.save_computer_option("vault_env", json!(value), cx)
                                }))
                        }),
                    );
                }
                body = body.child(panel().p(px(16.)).gap(px(8.))
                    .child(row().flex_wrap().justify_between()
                        .child(row().child(icons::icon(Icon::Lock,18.,theme::control_icon())).child(title("Vault connections")))
                        .child(options))
                    .child("Allow private bots to use approved PostgreSQL and HTTPS credentials on this Docker host.")
                    .child(div().text_size(px(12.)).text_color(theme::text_muted())
                        .child(if outdated {"Update the Linux helper, rebuild the Docker worker and reconnect to use Vault."}
                        else {"Requires a trusted host with the 0.2.1 worker or later. Each owner grants access in Vault. Web access can stay off."})));
            }
            let vm = &policy["vm"];
            let summary = format!(
                "{} vCPU · {} RAM · {} disk",
                vm["vcpu"],
                memory(&vm["ram_mib"]),
                memory(&vm["disk_mib"])
            );
            body = body.child(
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
                    .when(ui.advanced, |el| el.child(self.limits(policy, accent, cx))),
            );
        }
        body
    }

    fn display_picker(&self, mode: &str, accent: Hsla, cx: &Context<Self>) -> Div {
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
                    el.cursor_pointer()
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
            "headless" => "Terminal and Python only. No desktop or screen sharing.",
            "desktop" => "Start Xfce on wake. Bots can view and control the desktop on request.",
            _ => "Open the desktop to let your bot view and control it on request.",
        };
        panel()
            .p(px(16.))
            .gap(px(8.))
            .child(
                row()
                    .flex_wrap()
                    .justify_between()
                    .child(
                        row()
                            .child(icons::icon(Icon::DeviceDesktop, 18., theme::control_icon()))
                            .child(title("Display mode")),
                    )
                    .child(tabs),
            )
            .child(div().child(detail))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::text_muted())
                    .child("Applies to all private bots on their next wake."),
            )
    }

    fn runtime_picker(&self, accent: Hsla, cx: &Context<Self>) -> Div {
        let ui = &self.runner_ui;
        let mut buttons = row().flex_wrap();
        for key in ["docker", "kvm"] {
            buttons = buttons.child(compact_button(
                format!("runtime-{key}"),
                runtime_name(key),
                (ui.selected == key || key == "docker" && ui.selected.is_empty()).then_some(accent),
                !ui.busy && !ui.installing && ui.install.is_none(),
                cx.listener(move |app, _, _, cx| {
                    app.runner_ui.selected = key.into();
                    app.runner_ui.message.clear();
                    cx.notify();
                }),
            ));
        }
        buttons
    }

    fn host_picker(&self, accent: Hsla, cx: &Context<Self>) -> Div {
        let ui = &self.runner_ui;
        let selected = ui.destination.unwrap_or(Destination::Linux);
        let mut body = panel().p(px(18.)).gap(px(16.));
        let enabled = !ui.installing && !ui.busy;
        if self.supports_lima() {
            let mut locations = row().gap(px(10.));
            for (dest, icon, label, subtitle) in [
                (
                    Destination::Linux,
                    Icon::Server,
                    "Linux server",
                    "Docker or QEMU/KVM",
                ),
                (
                    Destination::Local,
                    Icon::DeviceDesktop,
                    "Local VM",
                    "Docker with Lima",
                ),
            ] {
                let active = dest == selected;
                locations = locations.child(
                    row()
                        .id(label)
                        .flex_1()
                        .min_w_0()
                        .rounded(px(12.))
                        .p(px(12.))
                        .gap(px(10.))
                        .bg(if active {
                            theme::elevated()
                        } else {
                            theme::surface_recessed()
                        })
                        .when(enabled, |s| {
                            s.cursor_pointer()
                                .hover(|h| h.bg(theme::hover_strong()))
                                .on_click(cx.listener(move |app, _, _, cx| {
                                    app.runner_ui.destination = Some(dest);
                                    app.runner_ui.message.clear();
                                    cx.notify();
                                }))
                        })
                        .child(icons::icon(icon, 21., theme::control_icon()))
                        .child(
                            column()
                                .gap(px(1.))
                                .flex_1()
                                .child(title(label))
                                .child(div().text_size(px(12.)).child(subtitle)),
                        )
                        .child(icons::icon(
                            if active {
                                Icon::CircleCheck
                            } else {
                                Icon::Circle
                            },
                            18.,
                            if active {
                                theme::pr_open_green()
                            } else {
                                theme::text_muted()
                            },
                        )),
                );
            }
            body = body.child(locations);
        } else {
            body = body.child(
                row()
                    .child(icons::icon(Icon::Server, 20., theme::control_icon()))
                    .child(title("Linux server")),
            );
        }
        if selected == Destination::Local {
            let (summary,button)=match ui.lab_state.as_str(){
                "running"=>("boots-lab is running. Connect the existing VM without reinstalling it.", "Connect VM"),
                "stopped"=>("boots-lab is installed and currently off.", "Start & connect"),
                "absent"=>("Create boots-lab with Debian and Docker. Uses 4 CPUs, 6 GiB RAM and up to 30 GiB disk.","Create VM"),
                "missing"=>return body.child("Install Lima with Homebrew or choose a Linux server."),
                "incompatible"=>return body.child("boots-lab needs ARM64 and no shared folders. Choose a Linux server to use a different host."),
                ""=>return body.child("Checking for a local VM…"),
                _=>return body.child("Lima is unavailable. Check boots-lab and refresh."),
            };
            return body
                .child(summary)
                .child(row().justify_end().child(compact_button(
                    "start-lab",
                    button,
                    Some(accent),
                    enabled,
                    cx.listener(|app, _, _, cx| app.start_lab(cx)),
                )));
        }
        let mode = if ui.selected == "kvm" {
            "kvm"
        } else {
            "docker"
        };
        body = body.child(
            row()
                .flex_wrap()
                .justify_between()
                .child(title("Runtime"))
                .child(self.runtime_picker(accent, cx)),
        );
        if mode == "kvm" {
            body =
                body.child("Requires x86_64 Linux with KVM, QEMU 7.2+ and delegated cgroups v2.");
        }
        let Some(origin) = self.origin() else {
            return body.child("Connect Boots to a verified HTTPS server to pair a Linux host.");
        };
        let manual = origin.starts_with("https://");
        let mut actions = row().flex_wrap().justify_end();
        if manual {
            actions = actions.child(compact_button(
                "pair-manual",
                "Pair manually",
                None,
                enabled,
                cx.listener(move |app, _, _, cx| {
                    app.install_action(Some(json!({"action":"begin","runtime":mode})), cx)
                }),
            ));
        }
        if cfg!(unix)
            && let Some(input) = &ui.ssh
        {
            body=body.child(column().gap(px(6.)).child(labeled_field("SSH host or alias",input.clone()))
                .child(div().px(px(14.)).child("Boots installs its worker over SSH. Use a trusted non-root account with key access and Python 3.11+. Keep Boots open.")));
            actions = actions.child(compact_button(
                "pair-ssh",
                "Connect server",
                Some(accent),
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
                    app.start_host(Some(host), false, cx)
                }),
            ));
        } else if !manual {
            return body.child("Connect Boots to an HTTPS server to pair a remote host.");
        }
        if manual {
            body =
                body.child("For a server that stays online after you quit Boots, pair manually.");
        }
        body.child(actions)
    }

    fn host_view(&self, w: &Install, accent: Hsla, cx: &Context<Self>) -> Div {
        let ui = &self.runner_ui;
        let enabled = !ui.installing && !ui.busy;
        let managed = ui.helper.is_some();
        let source = if managed && ui.destination == Some(Destination::Local) {
            "Local VM · Linux"
        } else if managed {
            "Linux server · SSH"
        } else {
            "Linux server"
        };
        let matches = ui
            .policy
            .as_ref()
            .is_some_and(|p| p["runtime"] == w.runtime);
        let mut main = column()
            .p(px(18.))
            .gap(px(14.))
            .child(host_header(w, source));
        let text = match w.phase.as_str() {
            "pairing" if !managed => {
                "Run the command below in a trusted Boots checkout on the Linux server. Use a non-root account with Python 3.11+."
            }
            "pairing" | "inspecting" => "Checking the Linux host and runtime…",
            "approved" | "applying" => "Building the worker on the host. Keep the connection open.",
            "blocked" => "Install the missing requirements on the host, then retry the checks.",
            "failed" => {
                "Setup failed. Check host permissions, storage and dependencies before retrying."
            }
            "expired" => "This setup expired. Close it and reconnect to request a new code.",
            _ if !w.online => {
                "The host stopped reporting. Check its connection and refresh before reconnecting."
            }
            "review" => "Review the build below. Approval expires after five minutes.",
            "ready" if !matches => {
                "Save the selected runtime in Resource limits before enabling computers."
            }
            "ready" if managed => {
                "Private bots can run Linux commands here when their owners ask. Keep Boots open while they run."
            }
            "ready" => {
                "Private bots can run Linux commands here when their owners ask. Keep the Linux helper running."
            }
            "connecting" => "Enabling computers…",
            "connected" if !w.terminal => {
                "Reconnect with an updated helper to enable Linux commands in private chats."
            }
            "connected" if w.runtime == "docker" && w.browser_sandbox == Some(false) => {
                "Chromium’s sandbox check failed. Check Linux user namespaces and the Boots AppArmor profile, then reconnect."
            }
            "connected" if w.runtime == "docker" && w.browser_sandbox.is_none() => {
                "Update the Linux helper and rebuild the worker image to verify Chromium’s sandbox."
            }
            "connected" if managed => {
                "Private bots can use the Linux terminal in chat. Keep Boots open."
            }
            "connected" => {
                "Private bots can use the Linux terminal in chat. Keep the Linux helper running."
            }
            _ => "Refresh to check the host.",
        };
        main = main.child(text);
        if w.phase == "pairing" && !managed {
            if let Some(origin) = self.origin().filter(|v| v.starts_with("https://"))
                && let Some(code) = w.code.clone()
            {
                main=main.child(column().bg(theme::surface_recessed()).rounded(px(10.)).p(px(12.))
                    .child(row().flex_wrap().justify_between().child(BOOTSTRAP)
                        .child(copy_button("copy-worker","Copy command",BOOTSTRAP.into(),cx)))
                    .child(divider())
                    .child(row().flex_wrap().justify_between()
                        .child(div().min_w_0().flex_1().truncate().child(origin.clone()))
                        .child(copy_button("copy-origin","Copy server",origin,cx))))
                    .child("Verify the server address before entering the one-time code. The code expires in five minutes. Leave the helper running.")
                    .child(row().child(copy_button("copy-pair","Copy code",code,cx)));
            } else {
                main =
                    main.child("Close this setup and start a new connection to get a fresh code.");
            }
        }
        if w.phase == "connected"
            && let Some(setup) = &ui.setup
        {
            main = main.child(activity(setup));
        }
        if matches!(w.phase.as_str(), "approved" | "applying")
            && let Some(event) = w.events.last()
        {
            main = main.child(format!("Latest build step · {event}"));
        }
        if w.phase == "review" {
            if managed && matches {
                main=main.child("After the build, private bots can run Linux commands here when their owners ask.");
            }
            main=main.child(column().bg(theme::surface_recessed()).p(px(12.)).rounded(px(10.))
                .child(title("Build boots-worker:local"))
                .child("Downloads packages and replaces the local Docker image. Stop all computers before approving.")
                .when(w.runtime=="kvm",|s|s.child("Creates the kernel, initrd and a 2 GiB read-only disk in vm-assets."))
                .child(row().flex_wrap().child(copy_button("copy-plan","Copy full plan",serde_json::to_string_pretty(&w.plan).unwrap_or_default(),cx)))
                .child("Plan SHA-256")
                .children(w.plan["approval"].as_str().unwrap_or_default().as_bytes().chunks(32).map(|chunk|
                    div().text_size(px(12.)).child(String::from_utf8_lossy(chunk).into_owned()))));
        }
        let occupied = ui
            .setup
            .as_ref()
            .is_some_and(|s| s.active + s.idle + s.stopping > 0);
        let must_stop = occupied && w.online && matches!(w.phase.as_str(), "connected" | "review");
        let mut actions = row().flex_wrap().justify_end();
        if must_stop {
            actions = actions.child(
                div()
                    .flex_1()
                    .child("Stop all computers and refresh to continue."),
            );
        }
        if !matches!(w.phase.as_str(), "applying" | "approved") {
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
        }
        if w.phase == "ready" && w.online && matches {
            let id = w.id.clone();
            actions = actions.child(compact_button(
                "enable-computers",
                "Enable computers",
                Some(accent),
                enabled,
                cx.listener(move |app, _, _, cx| {
                    app.install_action(Some(json!({"action":"connect","id":id})), cx)
                }),
            ));
        }
        if let Some(request) = w.approval() {
            let id = w.id.clone();
            let enable = managed && matches;
            actions = actions.child(compact_button(
                "approve-build",
                if enable {
                    "Build & enable"
                } else {
                    "Approve & build"
                },
                Some(accent),
                enabled && !must_stop,
                cx.listener(move |app, _, _, cx| {
                    app.runner_ui.enable_when_ready = enable.then(|| id.clone());
                    app.install_action(Some(request.clone()), cx)
                }),
            ));
        }
        if !matches!(w.phase.as_str(), "approved" | "applying") {
            main = main.child(actions);
        }
        let mut body = panel().child(main);
        if w.probe.is_object() || w.phase == "failed" {
            let show_issue = matches!(w.phase.as_str(), "blocked" | "failed");
            let open = ui.diagnostics || show_issue;
            let (available, missing) = checks(w);
            let summary = if missing.is_empty() {
                format!("{} passed", available.len())
            } else {
                format!("{} missing", missing.len())
            };
            body = body.child(divider());
            if !show_issue {
                body = body.child(disclosure(
                    "host-checks",
                    Icon::ShieldCheck,
                    "Host checks",
                    summary,
                    open,
                    cx.listener(|app, _, _, cx| {
                        app.runner_ui.diagnostics = !app.runner_ui.diagnostics;
                        cx.notify();
                    }),
                ));
            }
            if open {
                let mut checks = column().px(px(18.)).pb(px(16.)).pt(px(6.));
                for (key, name) in missing {
                    checks = checks.child(
                        row()
                            .child(icons::icon(Icon::AlertCircle, 16., theme::accent_primary()))
                            .child(title(name)),
                    );
                    if let Some(step) = ui.setup.as_ref().and_then(|s| s.steps.get(key)) {
                        checks = checks.child(step.clone());
                    }
                }
                if !available.is_empty() {
                    checks = checks.child(
                        row()
                            .items_start()
                            .child(icons::icon(Icon::CircleCheck, 17., theme::pr_open_green()))
                            .child(div().flex_1().child(available.join(" · "))),
                    );
                }
                let mut buttons = row().flex_wrap();
                if w.online && matches!(w.phase.as_str(), "blocked" | "failed" | "review" | "ready")
                {
                    let id = w.id.clone();
                    buttons = buttons.child(compact_button(
                        "retry-plan",
                        "Retry checks",
                        None,
                        enabled,
                        cx.listener(move |app, _, _, cx| {
                            app.install_action(Some(json!({"action":"retry","id":id})), cx)
                        }),
                    ));
                }
                if w.phase == "blocked" {
                    let cmd = if w.runtime == "kvm" {
                        "apt-get -s install python3 curl docker.io qemu-system-x86 systemd"
                    } else {
                        "apt-get -s install python3 curl docker.io"
                    };
                    buttons = buttons.child(copy_button(
                        "copy-package-check",
                        "Copy Debian dry run",
                        cmd.into(),
                        cx,
                    ));
                }
                body = body.child(checks.child(buttons));
            }
        }
        body
    }

    fn limits(&self, policy: &Value, accent: Hsla, cx: &Context<Self>) -> Div {
        let ui = &self.runner_ui;
        let mut body = column().px(px(16.)).pb(px(16.)).gap(px(14.));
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
                body=body.child(if setup.hosts.is_empty(){
                    "Connect a host that supports this runtime before switching."
                }else{"Every registered supervisor must support the selected runtime before switching."});
            }
            if switching && reserved > 0 {
                body = body.child("Wait for all machines to stop before switching.")
            }
        }
        for (row, fields) in ui.fields.chunks(3).enumerate() {
            if row == 1 {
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
                .child(if overrides == 0 {
                    "Applies to all bots".to_owned()
                } else {
                    format!("{overrides} bot overrides preserved")
                })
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
