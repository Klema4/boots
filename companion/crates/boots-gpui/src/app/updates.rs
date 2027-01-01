//! The notice about a newer version of the app or the server.

use super::*;
use crate::widgets::compact_button;

#[derive(Default)]
pub(super) struct Updates {
    desktop: Option<String>,
    dismissed_desktop: Option<String>,
    pub(super) dismissed_server: Option<String>,
}

impl BootsApp {
    pub(super) fn watch_updates(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                let result = runtime::run(boots_updates::check()).await;
                if this
                    .update(cx, |app, cx| {
                        if let Ok(version) = result
                            && version != app.updates.desktop
                        {
                            app.updates.desktop = version;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor()
                    .timer(boots_updates::INTERVAL)
                    .await;
            }
        })
        .detach();
    }

    pub(super) fn update_bars(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let mut bars = Vec::new();
        let server = self
            .members
            .iter()
            .find(|m| m.me && m.admin)
            .and_then(|m| m.server_update.as_ref())
            .filter(|v| boots_updates::stable(v));
        for (is_server, version, dismissed) in [
            (
                false,
                self.updates.desktop.as_ref(),
                &self.updates.dismissed_desktop,
            ),
            (true, server, &self.updates.dismissed_server),
        ] {
            let Some(version) = version.filter(|v| Some(*v) != dismissed.as_ref()).cloned() else {
                continue;
            };
            let (product, action, url) = if is_server {
                (
                    "Server",
                    "How to update",
                    format!(
                        "https://github.com/Klema4/boots/blob/v{version}/docs/server.md#updates"
                    ),
                )
            } else {
                ("Desktop", "Download", desktop_url(&version))
            };
            bars.push(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .px(px(16.))
                    .py(px(8.))
                    .gap(px(8.))
                    .bg(theme::surface_card())
                    .font_family("Instrument Sans")
                    .text_size(px(theme::LABEL))
                    .text_color(theme::text_primary())
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(format!("Boots {product} {version} is available")),
                    )
                    .child(compact_button(
                        format!("update-{product}"),
                        action,
                        Some(theme::accent_primary()),
                        true,
                        move |_, _, cx| cx.open_url(&url),
                    ))
                    .child(compact_button(
                        format!("later-{product}"),
                        "Later",
                        None,
                        true,
                        cx.listener(move |app, _, _, cx| {
                            if is_server {
                                app.updates.dismissed_server = Some(version.clone());
                            } else {
                                app.updates.dismissed_desktop = Some(version.clone());
                            }
                            cx.notify();
                        }),
                    ))
                    .into_any_element(),
            );
        }
        bars
    }
}

fn desktop_url(version: &str) -> String {
    let releases = "https://github.com/Klema4/boots/releases";
    match std::env::consts::OS {
        "macos" => format!("{releases}/download/v{version}/Boots-macOS.dmg"),
        "windows" => format!("{releases}/download/v{version}/Boots-Windows.exe"),
        // Linux users choose between the Debian package and the portable archive.
        _ => format!("{releases}/tag/v{version}"),
    }
}
