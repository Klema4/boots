//! The computer of a bot: its state, waking it up and putting it to sleep.

use super::*;
use crate::widgets::computer_status_card;
use boots_client::runners::{Computer, ComputerAction};

#[derive(Default)]
pub(super) struct ComputerUi {
    bot: Option<String>,
    sequence: u64,
    opened: bool,
    busy: bool,
    status: Option<Computer>,
    error: Option<String>,
    image: Option<Arc<Image>>,
}

fn label(state: &str) -> &'static str {
    match state {
        "not_set_up" => "Not set up",
        "sleeping" => "Sleeping",
        "starting" => "Starting",
        "running" => "Running",
        "stopping" => "Stopping",
        _ => "Error",
    }
}
fn can_wake(v: &Computer) -> bool {
    v.configured && v.generation.is_none() && matches!(v.state.as_str(), "sleeping" | "error")
}
impl BootsApp {
    pub(super) fn private_bot(&self) -> Option<String> {
        self.selected_bot()
            .filter(|b| b.owned && !b.shared && !b.is_global)
            .map(|b| b.id.clone())
    }
    pub(crate) fn refresh_computer(&mut self, cx: &mut Context<Self>) {
        self.detect_lab(cx);
        self.computer_request(ComputerAction::Inspect, cx)
    }
    fn computer_request(&mut self, action: ComputerAction, cx: &mut Context<Self>) {
        let bot = self.private_bot();
        let seq = self.computer.sequence.wrapping_add(1);
        if self.computer.bot != bot {
            self.computer = ComputerUi {
                bot: bot.clone(),
                ..Default::default()
            };
        }
        self.computer.sequence = seq;
        let Some(bot) = bot else { return };
        let Ok(client) = self.client() else { return };
        let account = self.creds.as_ref().map(|c| c.paired_at.clone());
        self.computer.busy = true;
        self.computer.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let mut request = Some(action);
            loop {
                let (api, id) = (client.clone(), bot.clone());
                let op = request.take().unwrap_or(ComputerAction::Inspect);
                let result = runtime::run(async move { api.computer(&id, op).await }).await;
                let delay = this
                    .update(cx, |app, cx| {
                        if app.computer.sequence != seq
                            || app.private_bot().as_ref() != Some(&bot)
                            || app.creds.as_ref().map(|c| &c.paired_at) != account.as_ref()
                        {
                            return None;
                        }
                        let ui = &mut app.computer;
                        ui.busy = false;
                        cx.notify();
                        match result {
                            Ok(v) => {
                                let delay = match v.state.as_str() {
                                    "starting" | "stopping" => 1,
                                    "running" => 5,
                                    _ => 20,
                                };
                                if ui.status.as_ref().and_then(|s| s.preview.as_ref())
                                    != v.preview.as_ref()
                                {
                                    ui.image = v
                                        .preview
                                        .as_deref()
                                        .and_then(|p| BASE64.decode(p).ok())
                                        .map(|data| {
                                            Arc::new(Image::from_bytes(ImageFormat::Png, data))
                                        });
                                }
                                ui.status = Some(v);
                                Some(delay)
                            }
                            Err(e) => {
                                ui.status = None;
                                ui.image = None;
                                ui.error = Some(e.to_string());
                                None
                            }
                        }
                    })
                    .ok()
                    .flatten();
                let Some(delay) = delay else { break };
                cx.background_executor()
                    .timer(Duration::from_secs(delay))
                    .await;
                if !this
                    .update(cx, |app, _| {
                        app.computer.sequence == seq
                            && app.private_bot().as_ref() == Some(&bot)
                            && app.creds.as_ref().map(|c| &c.paired_at) == account.as_ref()
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn computer_card(
        &self,
        shape: BlobShape,
        accent: gpui::Hsla,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let ui = &self.computer;
        let bot = self.private_bot();
        let allowed = bot.is_some() && ui.bot == bot;
        let state = if !allowed {
            "Private bots only"
        } else if let Some(v) = &ui.status {
            if !v.configured && v.state == "not_set_up" && self.lab_found() {
                "VM detected"
            } else {
                label(&v.state)
            }
        } else if ui.error.is_some() {
            "Error"
        } else {
            "Checking…"
        };
        let mut body = div()
            .flex()
            .flex_col()
            .w_full()
            .flex_shrink_0()
            .child(rail_section_header("Computer", None))
            .child(computer_status_card(
                state,
                shape,
                accent,
                cx.listener(|app, _, _, cx| {
                    if app.private_bot().is_none() {
                        return;
                    }
                    app.computer.opened = !app.computer.opened;
                    if app.computer.opened {
                        app.refresh_computer(cx)
                    }
                    cx.notify();
                }),
            ));
        if !ui.opened || !allowed {
            return body;
        }
        let mut detail = panel()
            .mt(px(6.))
            .p(px(10.))
            .gap(px(7.))
            .text_size(px(12.))
            .text_color(theme::text_secondary());
        let mut buttons = div().flex().flex_wrap().gap(px(5.));
        if let Some(message) = &ui.error {
            detail = detail.child(crate::widgets::error_notice(message.clone()))
        }
        if let Some(v) = &ui.status {
            let mode = if v.runtime == "kvm" {
                "QEMU/KVM"
            } else {
                "Docker"
            };
            let display = match v.display_mode.as_deref() {
                Some("headless") => " · Headless",
                Some("desktop") => " · Desktop",
                Some("on_demand") => " · On demand",
                _ => "",
            };
            detail = detail.child(format!(
                "{mode}{display} · Sleeps after {} s",
                v.idle_seconds
            ));
            if v.configured && !v.delegated {
                detail = detail.child(if v.web { "Public HTTPS" } else { "Offline" });
                if v.desktop {
                    detail=detail.child("Your bot can send screenshots to its model and use the mouse and keyboard. Take control to pause bot actions.");
                }
            }
            if v.delegated {
                detail = detail.child("CLI workspace. Cancel active work in chat before stopping.");
            } else if let Some((message, at)) = &v.log {
                let when = chrono::DateTime::from_timestamp(*at, 0)
                    .map(|d| d.format("%H:%M:%S UTC").to_string())
                    .unwrap_or_default();
                detail = detail.child(format!("{message} · {when}"));
            }
            if !v.configured && !v.delegated {
                if self.admin() {
                    let local = self.lab_found() && v.runtime == "docker";
                    if local {
                        buttons = buttons.child(compact_button(
                            "computer-lab",
                            "Install & set up",
                            Some(accent),
                            !ui.busy,
                            cx.listener(|app, _, window, cx| {
                                app.start_lab(cx);
                                app.open_settings(SettingsTab::Computers, window, cx);
                            }),
                        ));
                    }
                    buttons = buttons.child(compact_button(
                        "computer-setup",
                        if local { "Linux server" } else { "Install & set up" },
                        (!local).then_some(accent),
                        !ui.busy,
                        cx.listener(|app, _, window, cx| {
                            app.open_settings(SettingsTab::Computers, window, cx);
                            app.select_server(cx);
                        }),
                    ));
                } else {
                    detail = detail.child("Ask the server admin to connect a Computer host.")
                }
            }
            if can_wake(v) {
                buttons = buttons.child(compact_button(
                    "computer-wake",
                    "Wake",
                    Some(accent),
                    !ui.busy,
                    cx.listener(|app, _, _, cx| app.computer_request(ComputerAction::Wake, cx)),
                ));
            }
            if v.state == "running"
                && v.desktop
                && let Some(id) = v.generation.clone()
            {
                buttons = buttons.child(compact_button(
                    "computer-desktop",
                    "Open desktop",
                    Some(accent),
                    true,
                    cx.listener(move |app, _, window, cx| app.open_desktop(id.clone(), window, cx)),
                ));
            }
            if let Some(id) = v.generation.clone().filter(|_| v.can_stop) {
                buttons = buttons.child(compact_button(
                    "computer-stop",
                    "Stop",
                    None,
                    !ui.busy,
                    cx.listener(move |app, _, _, cx| {
                        app.computer_request(ComputerAction::Stop(id.clone()), cx)
                    }),
                ));
            }
            if let Some(text) = v.inventory.as_ref().filter(|_| !v.desktop) {
                detail = detail.child("Workspace at wake · Snapshot only");
                for line in text.lines().take(10) {
                    detail = detail.child(div().truncate().child(line.to_owned()));
                }
                if let Some(image) = &ui.image {
                    detail = detail.child("preview.png").child(
                        gpui::img(image.clone())
                            .w_full()
                            .h(px(128.))
                            .object_fit(gpui::ObjectFit::Contain),
                    );
                }
            }
        }
        buttons = buttons.child(compact_button(
            "computer-refresh",
            "Refresh",
            None,
            !ui.busy,
            cx.listener(|app, _, _, cx| app.refresh_computer(cx)),
        ));
        body = body.child(detail.child(buttons));
        body
    }
}

#[test]
fn computer_labels_and_controls_follow_the_worker() {
    let mut view:Computer=serde_json::from_value(serde_json::json!({"state":"sleeping","configured":true,"runtime":"docker","idle_seconds":30})).unwrap();
    assert_eq!(label(&view.state), "Sleeping");
    assert!(can_wake(&view));
    for state in ["not_set_up", "starting", "running", "stopping"] {
        view.state = state.into();
        assert!(!can_wake(&view));
    }
    view.state = "error".into();
    view.generation = Some("existing".into());
    assert!(!can_wake(&view));
}
