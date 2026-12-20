use std::time::Duration;

use boots_client::{
    ConnectorCatalogEntry, ConnectorView, CreateConnectorRequest, StartOAuthRequest,
    UpdateConnectorRequest,
};
use gpui::{
    ClipboardItem, Context, Focusable, FontWeight, Hsla, IntoElement, ParentElement, Styled,
    Window, div, prelude::*, px, rgb,
};

use crate::app::{BootsApp, Overlay, SettingsTab};
use crate::icons;
use crate::line_input;
use crate::runtime;
use crate::theme;
use crate::widgets::{
    compact_button, danger_button, modal_close, panel, rail_card, settings_group_title, tab_pill,
    toggle_switch,
};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ConnectorCategory {
    #[default]
    All,
    Email,
    Developer,
    Productivity,
    Communication,
    Custom,
}

impl ConnectorCategory {
    pub(crate) const ALL: [ConnectorCategory; 6] = [
        ConnectorCategory::All,
        ConnectorCategory::Email,
        ConnectorCategory::Developer,
        ConnectorCategory::Productivity,
        ConnectorCategory::Communication,
        ConnectorCategory::Custom,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            ConnectorCategory::All => "All",
            ConnectorCategory::Email => "Email",
            ConnectorCategory::Developer => "Developer",
            ConnectorCategory::Productivity => "Productivity",
            ConnectorCategory::Communication => "Communication",
            ConnectorCategory::Custom => "Custom",
        }
    }

    fn matches(self, category: &str) -> bool {
        self == ConnectorCategory::All || category.eq_ignore_ascii_case(self.label())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ConnectorAuthMode {
    #[default]
    Token,
    OAuth,
}

#[derive(Clone, Debug)]
pub(crate) struct ToolActivity {
    pub(crate) connector: String,
    pub(crate) tool: String,
    pub(crate) summary: String,
    pub(crate) done: bool,
    pub(crate) ok: bool,
}

pub(crate) fn provider_accent(provider: &str, catalog: &[ConnectorCatalogEntry]) -> Hsla {
    if let Some(entry) = catalog.iter().find(|e| e.id == provider) {
        if let Some(c) = theme::parse_hex_color(&entry.accent_hex) {
            return c;
        }
    }
    match provider {
        "gmail" => rgb(0xea4335).into(),
        "outlook" => rgb(0x0078d4).into(),
        "github" => rgb(0xf0f0f0).into(),
        "google_calendar" => rgb(0x4285f4).into(),
        "google_drive" => rgb(0x34a853).into(),
        "notion" => rgb(0xe5e5e5).into(),
        "linear" => rgb(0x5e6ad2).into(),
        "slack" => rgb(0xe01e5a).into(),
        "mcp" => rgb(0xff9310).into(),
        _ => theme::accent_primary(),
    }
}

pub(crate) fn connector_badge(provider: &str, color: Hsla, size: f32) -> impl IntoElement {
    let icon_sz = (size * 0.56).round();
    div()
        .flex_shrink_0()
        .size(px(size))
        .rounded(px((size * 0.28).round()))
        .bg(color.opacity(0.14))
        .border_1()
        .border_color(color.opacity(0.30))
        .flex()
        .items_center()
        .justify_center()
        .child(icons::icon(icons::connector_icon(provider), icon_sz, color))
}

fn status_pill(label: &'static str, fg: Hsla) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .px(px(8.))
        .py(px(2.))
        .rounded_full()
        .bg(fg.opacity(0.14))
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(label)
}

fn meta_chip(label: String) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .px(px(7.))
        .py(px(1.))
        .rounded(px(6.))
        .bg(theme::code_chip_bg())
        .text_size(px(11.))
        .text_color(theme::code_chip_text())
        .child(label)
}

fn open_url_in_browser(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("/usr/bin/open")
            .arg(url)
            .spawn()?;
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(url).spawn()?;
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()?;
        return Ok(());
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "cannot open browser on this platform",
        ))
    }
}

fn is_google_provider(provider: &str) -> bool {
    matches!(provider, "gmail" | "google_calendar" | "google_drive")
}

impl BootsApp {
    pub(crate) fn active_connectors_count(&self) -> usize {
        self.connectors
            .iter()
            .filter(|c| c.enabled && c.enabled_for_bot && c.status == "connected")
            .count()
    }

    pub(crate) fn fetch_connectors(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        let bot_id = self.selected_bot_id.clone();
        cx.spawn(async move |this, cx| {
            let catalog_res = runtime::block_on(client.list_connector_catalog());
            let list_res = runtime::block_on(client.list_connectors(bot_id.as_deref()));
            let _ = this.update(cx, |app, cx| {
                if let Ok(cat) = catalog_res {
                    app.connector_catalog = cat.providers;
                    app.oauth_redirect_uri = cat.oauth_redirect_uri;
                    app.google_oauth_status = cat.google_oauth;
                }
                match list_res {
                    Ok(list) => {
                        app.connectors = list;
                    }
                    Err(e) => {
                        app.connector_error = Some(format!("Could not load connectors: {e}"));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_connectors_settings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_settings(SettingsTab::Connectors, window, cx);
    }

    pub(crate) fn open_connector_form(
        &mut self,
        provider_id: String,
        editing: Option<ConnectorView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entry = self
            .connector_catalog
            .iter()
            .find(|e| e.id == provider_id)
            .cloned();

        self.connector_form_provider = Some(provider_id.clone());
        self.connector_form_editing_id = editing.as_ref().map(|c| c.id.clone());
        self.connector_form_error = None;
        self.connector_form_saving = false;
        self.connector_oauth_waiting = false;
        self.connector_confirm_delete_id = None;
        self.connector_override_google_oauth = false;
        self.connector_form_allow_write = editing.as_ref().is_some_and(|c| c.allow_write);

        let default_mode = match entry.as_ref().and_then(|e| e.auth_methods.first()).map(String::as_str) {
            Some("oauth") => ConnectorAuthMode::OAuth,
            _ => ConnectorAuthMode::Token,
        };
        self.connector_auth_mode = default_mode;

        let placeholder = entry
            .as_ref()
            .map(|e| e.token_placeholder.clone())
            .unwrap_or_else(|| "Paste token…".into());
        self.conn_token_field.update(cx, |f, cx| {
            f.clear(cx);
            f.set_placeholder(placeholder, cx);
        });
        self.conn_label_field.update(cx, |f, cx| {
            if let Some(ref c) = editing {
                f.set_content(c.label.clone(), cx);
            } else {
                f.clear(cx);
            }
        });
        self.conn_mcp_url_field.update(cx, |f, cx| {
            if let Some(url) = editing.as_ref().and_then(|c| c.mcp_url.clone()) {
                f.set_content(url, cx);
            } else {
                f.clear(cx);
            }
        });
        self.conn_client_id_field.update(cx, |f, cx| f.clear(cx));
        self.conn_client_secret_field
            .update(cx, |f, cx| f.clear(cx));
        self.conn_tenant_field.update(cx, |f, cx| f.clear(cx));

        let shared_google_ready = is_google_provider(&provider_id)
            && self
                .google_oauth_status
                .as_ref()
                .is_some_and(|s| s.configured);
        let focus_target = if provider_id == "mcp" {
            self.conn_mcp_url_field.read(cx).focus_handle(cx)
        } else if default_mode == ConnectorAuthMode::OAuth {
            if shared_google_ready {
                self.settings_focus.clone()
            } else {
                self.conn_client_id_field.read(cx).focus_handle(cx)
            }
        } else {
            self.conn_token_field.read(cx).focus_handle(cx)
        };
        window.focus(&focus_target, cx);
        cx.notify();
    }

    pub(crate) fn close_connector_form(&mut self, cx: &mut Context<Self>) {
        self.connector_form_provider = None;
        self.connector_form_editing_id = None;
        self.connector_form_error = None;
        self.connector_form_saving = false;
        self.connector_oauth_waiting = false;
        self.connector_override_google_oauth = false;
        self.connector_oauth_poll_seq = self.connector_oauth_poll_seq.wrapping_add(1);
        cx.notify();
    }

    pub(crate) fn submit_connector_form(&mut self, cx: &mut Context<Self>) {
        if self.connector_form_saving {
            return;
        }
        let Some(provider) = self.connector_form_provider.clone() else {
            return;
        };
        let Ok(client) = self.client() else {
            return;
        };
        let label = self.conn_label_field.read(cx).text().trim().to_string();
        let token = self.conn_token_field.read(cx).text().trim().to_string();
        let mcp_url = self.conn_mcp_url_field.read(cx).text().trim().to_string();
        let tenant = self.conn_tenant_field.read(cx).text().trim().to_string();
        let allow_write = self.connector_form_allow_write;
        let editing_id = self.connector_form_editing_id.clone();

        if provider == "mcp" && mcp_url.is_empty() && editing_id.is_none() {
            self.connector_form_error = Some("Enter the MCP server HTTP URL.".into());
            cx.notify();
            return;
        }
        if provider != "mcp" && token.is_empty() && editing_id.is_none() {
            self.connector_form_error = Some("Paste your access token or API key.".into());
            cx.notify();
            return;
        }

        self.connector_form_saving = true;
        self.connector_form_error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = if let Some(cid) = editing_id {
                let req = UpdateConnectorRequest {
                    label: (!label.is_empty()).then_some(label),
                    allow_write: Some(allow_write),
                    access_token: (provider != "mcp" && !token.is_empty()).then(|| token.clone()),
                    bearer_token: (provider == "mcp" && !token.is_empty()).then_some(token),
                    mcp_url: (provider == "mcp" && !mcp_url.is_empty()).then_some(mcp_url),
                    ..Default::default()
                };
                runtime::block_on(client.update_connector(&cid, &req))
            } else {
                let req = CreateConnectorRequest {
                    provider: provider.clone(),
                    label: (!label.is_empty()).then_some(label),
                    access_token: (provider != "mcp" && !token.is_empty()).then(|| token.clone()),
                    bearer_token: (provider == "mcp" && !token.is_empty()).then_some(token),
                    mcp_url: (provider == "mcp" && !mcp_url.is_empty()).then_some(mcp_url),
                    tenant_id: (!tenant.is_empty()).then_some(tenant),
                    allow_write,
                    ..Default::default()
                };
                runtime::block_on(client.create_connector(&req))
            };

            let _ = this.update(cx, |app, cx| {
                app.connector_form_saving = false;
                match res {
                    Ok(view) => {
                        let name = view.label.clone();
                        app.close_connector_form(cx);
                        app.fetch_connectors(cx);
                        app.show_toast(format!("{name} connected"), cx);
                    }
                    Err(e) => {
                        app.connector_form_error = Some(format!("{e}"));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn clear_saved_google_oauth(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            match runtime::block_on(client.delete_google_oauth()) {
                Ok(status) => {
                    let _ = this.update(cx, |app, cx| {
                        app.google_oauth_status = Some(status);
                        app.connector_override_google_oauth = false;
                        app.show_toast("Saved Google OAuth credentials cleared", cx);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_toast(format!("Failed to clear: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn save_google_oauth_only(&mut self, cx: &mut Context<Self>) {
        let client_id = self.conn_client_id_field.read(cx).text().trim().to_string();
        let client_secret = self
            .conn_client_secret_field
            .read(cx)
            .text()
            .trim()
            .to_string();
        if client_id.is_empty() || client_secret.is_empty() {
            self.connector_form_error = Some("Enter both Client ID and Client Secret.".into());
            cx.notify();
            return;
        }
        let Ok(client) = self.client() else {
            return;
        };
        self.connector_form_saving = true;
        self.connector_form_error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            match runtime::block_on(client.save_google_oauth(&client_id, &client_secret)) {
                Ok(status) => {
                    let _ = this.update(cx, |app, cx| {
                        app.connector_form_saving = false;
                        app.google_oauth_status = Some(status);
                        app.connector_override_google_oauth = false;
                        app.conn_client_id_field.update(cx, |f, cx| f.clear(cx));
                        app.conn_client_secret_field.update(cx, |f, cx| f.clear(cx));
                        app.show_toast("Shared Google OAuth app saved", cx);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.connector_form_saving = false;
                        app.connector_form_error = Some(format!("{e}"));
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn start_connector_oauth_flow(&mut self, cx: &mut Context<Self>) {
        if self.connector_form_saving {
            return;
        }
        let Some(provider) = self.connector_form_provider.clone() else {
            return;
        };
        let is_google = is_google_provider(&provider);
        let shared_ready = is_google
            && self
                .google_oauth_status
                .as_ref()
                .is_some_and(|s| s.configured);
        let use_shared = shared_ready && !self.connector_override_google_oauth;

        let client_id = self.conn_client_id_field.read(cx).text().trim().to_string();
        let client_secret = self
            .conn_client_secret_field
            .read(cx)
            .text()
            .trim()
            .to_string();
        if !use_shared && (client_id.is_empty() || client_secret.is_empty()) {
            self.connector_form_error = Some("Enter both Client ID and Client Secret.".into());
            cx.notify();
            return;
        }
        let tenant = self.conn_tenant_field.read(cx).text().trim().to_string();
        let allow_write = self.connector_form_allow_write;
        let Ok(client) = self.client() else {
            return;
        };

        self.connector_form_saving = true;
        self.connector_form_error = None;
        cx.notify();

        let prev_updated = self
            .connectors
            .iter()
            .find(|c| c.provider == provider)
            .map(|c| c.updated_at);
        let refresh_google_status = is_google && !use_shared;

        cx.spawn(async move |this, cx| {
            let req = StartOAuthRequest {
                client_id: (!use_shared).then_some(client_id),
                client_secret: (!use_shared).then_some(client_secret),
                redirect_uri: None,
                tenant_id: (!tenant.is_empty()).then_some(tenant),
                allow_write,
            };
            let res = runtime::block_on(client.start_connector_oauth(&provider, &req));
            let _ = this.update(cx, |app, cx| {
                app.connector_form_saving = false;
                match res {
                    Ok(resp) => {
                        app.oauth_redirect_uri = resp.redirect_uri;
                        if refresh_google_status {
                            app.connector_override_google_oauth = false;
                            app.fetch_connectors(cx);
                        }
                        if let Err(e) = open_url_in_browser(&resp.authorization_url) {
                            cx.write_to_clipboard(ClipboardItem::new_string(
                                resp.authorization_url.clone(),
                            ));
                            app.connector_form_error = Some(format!(
                                "Could not open browser ({e}). Authorization URL copied to clipboard."
                            ));
                        } else {
                            app.show_toast("Finish sign-in in your browser", cx);
                        }
                        app.connector_oauth_waiting = true;
                        app.poll_oauth_completion(provider.clone(), prev_updated, cx);
                        cx.notify();
                    }
                    Err(e) => {
                        app.connector_form_error = Some(format!("{e}"));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn poll_oauth_completion(
        &mut self,
        provider: String,
        prev_updated: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        let Ok(client) = self.client() else {
            return;
        };
        let bot_id = self.selected_bot_id.clone();
        self.connector_oauth_poll_seq = self.connector_oauth_poll_seq.wrapping_add(1);
        let seq = self.connector_oauth_poll_seq;

        cx.spawn(async move |this, cx| {
            for _ in 0..40 {
                cx.background_executor()
                    .timer(Duration::from_secs(3))
                    .await;
                let still_active = this
                    .update(cx, |app, _| {
                        app.connector_oauth_waiting
                            && app.connector_oauth_poll_seq == seq
                            && app.overlay == Overlay::Settings(SettingsTab::Connectors)
                    })
                    .unwrap_or(false);
                if !still_active {
                    break;
                }
                if let Ok(list) = runtime::block_on(client.list_connectors(bot_id.as_deref())) {
                    let completed = list.iter().find(|c| {
                        c.provider == provider
                            && c.status == "connected"
                            && Some(c.updated_at) != prev_updated
                    });
                    if let Some(conn) = completed {
                        let name = conn.label.clone();
                        let _ = this.update(cx, |app, cx| {
                            if app.connector_oauth_poll_seq == seq {
                                app.connectors = list;
                                app.close_connector_form(cx);
                                app.show_toast(format!("{name} connected"), cx);
                            }
                        });
                        break;
                    }
                }
            }
        })
        .detach();
    }

    pub(crate) fn test_connector_by_id(&mut self, id: String, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        self.connector_testing_id = Some(id.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = runtime::block_on(client.test_connector(&id));
            let _ = this.update(cx, |app, cx| {
                app.connector_testing_id = None;
                match res {
                    Ok(updated) => {
                        let status = updated.status.clone();
                        let name = updated.label.clone();
                        let err = updated.last_error.clone();
                        if let Some(slot) = app.connectors.iter_mut().find(|c| c.id == updated.id) {
                            *slot = updated;
                        }
                        if status == "connected" {
                            app.show_toast(format!("{name} is healthy"), cx);
                        } else {
                            app.show_toast(
                                format!("{name}: {}", err.unwrap_or_else(|| "check failed".into())),
                                cx,
                            );
                        }
                    }
                    Err(e) => {
                        app.show_toast(format!("Test failed: {e}"), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn toggle_connector_enabled(
        &mut self,
        id: String,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        let Ok(client) = self.client() else {
            return;
        };
        if let Some(c) = self.connectors.iter_mut().find(|c| c.id == id) {
            c.enabled = enabled;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let req = UpdateConnectorRequest {
                enabled: Some(enabled),
                ..Default::default()
            };
            match runtime::block_on(client.update_connector(&id, &req)) {
                Ok(updated) => {
                    let _ = this.update(cx, |app, cx| {
                        if let Some(slot) = app.connectors.iter_mut().find(|c| c.id == updated.id) {
                            *slot = updated;
                        }
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.fetch_connectors(cx);
                        app.show_toast(format!("Update failed: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn toggle_connector_write(
        &mut self,
        id: String,
        allow_write: bool,
        cx: &mut Context<Self>,
    ) {
        let Ok(client) = self.client() else {
            return;
        };
        if let Some(c) = self.connectors.iter_mut().find(|c| c.id == id) {
            c.allow_write = allow_write;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let req = UpdateConnectorRequest {
                allow_write: Some(allow_write),
                ..Default::default()
            };
            match runtime::block_on(client.update_connector(&id, &req)) {
                Ok(updated) => {
                    let _ = this.update(cx, |app, cx| {
                        if let Some(slot) = app.connectors.iter_mut().find(|c| c.id == updated.id) {
                            *slot = updated;
                        }
                        app.show_toast(
                            if allow_write {
                                "Write access enabled"
                            } else {
                                "Set to read-only"
                            },
                            cx,
                        );
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.fetch_connectors(cx);
                        app.show_toast(format!("Update failed: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn disconnect_connector(&mut self, id: String, cx: &mut Context<Self>) {
        if self.connector_confirm_delete_id.as_deref() != Some(id.as_str()) {
            self.connector_confirm_delete_id = Some(id);
            self.show_toast("Click Disconnect again to confirm", cx);
            cx.notify();
            return;
        }
        let Ok(client) = self.client() else {
            return;
        };
        self.connector_confirm_delete_id = None;
        cx.spawn(async move |this, cx| {
            match runtime::block_on(client.delete_connector(&id)) {
                Ok(()) => {
                    let _ = this.update(cx, |app, cx| {
                        app.connectors.retain(|c| c.id != id);
                        app.show_toast("Connector disconnected", cx);
                        cx.notify();
                    });
                }
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_toast(format!("Disconnect failed: {e}"), cx);
                    });
                }
            }
        })
        .detach();
    }

    pub(crate) fn toggle_bot_connector(
        &mut self,
        connector_id: String,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(bot_id) = self.selected_bot_id.clone() else {
            return;
        };
        let Ok(client) = self.client() else {
            return;
        };
        if let Some(c) = self.connectors.iter_mut().find(|c| c.id == connector_id) {
            c.enabled_for_bot = enabled;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            if let Err(e) =
                runtime::block_on(client.set_bot_connector_enabled(&bot_id, &connector_id, enabled))
            {
                let _ = this.update(cx, |app, cx| {
                    app.fetch_connectors(cx);
                    app.show_toast(format!("Update failed: {e}"), cx);
                });
            }
        })
        .detach();
    }

    // -----------------------------------------------------------------------
    // Settings → Connectors view
    // -----------------------------------------------------------------------
    pub(crate) fn render_settings_connectors(
        &mut self,
        accent: Hsla,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let category = self.connector_category;
        let catalog = self.connector_catalog.clone();
        let connected = self.connectors.clone();
        let load_error = self.connector_error.clone();
        let testing_id = self.connector_testing_id.clone();
        let confirm_del_id = self.connector_confirm_delete_id.clone();

        let filtered_catalog: Vec<ConnectorCatalogEntry> = catalog
            .iter()
            .filter(|e| category.matches(&e.category))
            .cloned()
            .collect();

        let form_el = self
            .connector_form_provider
            .clone()
            .and_then(|pid| catalog.iter().find(|e| e.id == pid).cloned())
            .map(|entry| self.render_connector_form(entry, accent, cx));

        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(14.))
                    .pt(px(4.))
                    .pb(px(6.))
                    .text_size(px(theme::CAPTION))
                    .line_height(px(18.))
                    .text_color(theme::text_secondary())
                    .child("Link external apps once on your server. Credentials stay encrypted and bots call tools on demand."),
            )
            .when_some(load_error, |el, msg| {
                el.child(
                    div()
                        .mx(px(14.))
                        .mt(px(6.))
                        .px(px(12.))
                        .py(px(8.))
                        .rounded(theme::radius_md())
                        .bg(theme::danger_bg())
                        .text_size(px(12.5))
                        .text_color(theme::danger_text())
                        .child(msg),
                )
            })
            .when_some(form_el, |el, panel_node| el.child(panel_node))
            // Connected apps section
            .when(!connected.is_empty(), |col| {
                col.child(settings_group_title("Connected"))
                    .child(rail_card(
                        connected
                            .iter()
                            .enumerate()
                            .map(|(idx, conn)| {
                                let badge_color = provider_accent(&conn.provider, &catalog);
                                let is_ok = conn.status == "connected";
                                let is_testing = testing_id.as_deref() == Some(conn.id.as_str());
                                let is_confirming =
                                    confirm_del_id.as_deref() == Some(conn.id.as_str());
                                let id_toggle = conn.id.clone();
                                let id_write = conn.id.clone();
                                let id_test = conn.id.clone();
                                let id_del = conn.id.clone();
                                let edit_copy = conn.clone();
                                let edit_provider = conn.provider.clone();
                                let cur_enabled = conn.enabled;
                                let cur_write = conn.allow_write;
                                let supports_write = conn.supports_write;

                                let subtitle = conn
                                    .account_label
                                    .as_deref()
                                    .map(|a| format!("{a} · {} tool{}", conn.tools_count, if conn.tools_count == 1 { "" } else { "s" }))
                                    .unwrap_or_else(|| format!("{} tool{}", conn.tools_count, if conn.tools_count == 1 { "" } else { "s" }));

                                div()
                                    .w_full()
                                    .px(px(14.))
                                    .py(px(12.))
                                    .when(idx > 0, |el| {
                                        el.border_t_1().border_color(theme::border_card())
                                    })
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .w_full()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(12.))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w(px(0.))
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(10.))
                                                    .child(connector_badge(&conn.provider, badge_color, 34.))
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(0.))
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(2.))
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap(px(8.))
                                                                    .child(
                                                                        div()
                                                                            .truncate()
                                                                            .text_size(px(theme::LABEL))
                                                                            .font_weight(FontWeight::MEDIUM)
                                                                            .text_color(theme::text_primary())
                                                                            .child(conn.label.clone()),
                                                                    )
                                                                    .child(if !conn.enabled {
                                                                        status_pill("Paused", theme::text_muted())
                                                                    } else if is_ok {
                                                                        status_pill("Connected", theme::pr_open_green())
                                                                    } else {
                                                                        status_pill("Error", theme::danger_text())
                                                                    })
                                                                    .when(conn.allow_write && supports_write, |el| {
                                                                        el.child(status_pill("Write", accent))
                                                                    }),
                                                            )
                                                            .child(
                                                                div()
                                                                    .truncate()
                                                                    .text_size(px(12.))
                                                                    .text_color(theme::text_secondary())
                                                                    .child(subtitle),
                                                            ),
                                                    ),
                                            )
                                            .child(toggle_switch(
                                                format!("conn-en-{}", conn.id),
                                                cur_enabled,
                                                accent,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.toggle_connector_enabled(
                                                        id_toggle.clone(),
                                                        !cur_enabled,
                                                        cx,
                                                    );
                                                }),
                                            )),
                                    )
                                    .when_some(conn.last_error.clone(), |el, err_msg| {
                                        el.child(
                                            div()
                                                .px(px(10.))
                                                .py(px(6.))
                                                .rounded(px(8.))
                                                .bg(theme::danger_bg())
                                                .text_size(px(12.))
                                                .text_color(theme::danger_text())
                                                .child(err_msg),
                                        )
                                    })
                                    .child(
                                        div()
                                            .w_full()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(8.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(8.))
                                                    .when(supports_write, |el| {
                                                        el.child(
                                                            div()
                                                                .text_size(px(12.))
                                                                .text_color(theme::text_secondary())
                                                                .child("Allow write"),
                                                        )
                                                        .child(toggle_switch(
                                                            format!("conn-wr-{}", conn.id),
                                                            cur_write,
                                                            accent,
                                                            cx.listener(move |this, _, _, cx| {
                                                                this.toggle_connector_write(
                                                                    id_write.clone(),
                                                                    !cur_write,
                                                                    cx,
                                                                );
                                                            }),
                                                        ))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(6.))
                                                    .child(compact_button(
                                                        format!("conn-test-{}", conn.id),
                                                        if is_testing { "Testing…" } else { "Test" },
                                                        None,
                                                        !is_testing,
                                                        cx.listener(move |this, _, _, cx| {
                                                            this.test_connector_by_id(
                                                                id_test.clone(),
                                                                cx,
                                                            );
                                                        }),
                                                    ))
                                                    .child(compact_button(
                                                        format!("conn-edit-{}", conn.id),
                                                        "Configure",
                                                        None,
                                                        true,
                                                        cx.listener(move |this, _, window, cx| {
                                                            this.open_connector_form(
                                                                edit_provider.clone(),
                                                                Some(edit_copy.clone()),
                                                                window,
                                                                cx,
                                                            );
                                                        }),
                                                    ))
                                                    .child(danger_button(
                                                        format!("conn-del-{}", conn.id),
                                                        if is_confirming {
                                                            "Confirm"
                                                        } else {
                                                            "Disconnect"
                                                        },
                                                        cx.listener(move |this, _, _, cx| {
                                                            this.disconnect_connector(
                                                                id_del.clone(),
                                                                cx,
                                                            );
                                                        }),
                                                    )),
                                            ),
                                    )
                                    .into_any_element()
                            })
                            .collect(),
                    ))
            })
            // Catalog section
            .child(settings_group_title("Add apps"))
            .child(
                div()
                    .px(px(6.))
                    .pb(px(10.))
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.))
                    .children(ConnectorCategory::ALL.iter().copied().map(|cat| {
                        let selected = category == cat;
                        tab_pill(
                            match cat {
                                ConnectorCategory::All => "conn-cat-all",
                                ConnectorCategory::Email => "conn-cat-email",
                                ConnectorCategory::Developer => "conn-cat-dev",
                                ConnectorCategory::Productivity => "conn-cat-prod",
                                ConnectorCategory::Communication => "conn-cat-comm",
                                ConnectorCategory::Custom => "conn-cat-custom",
                            },
                            cat.label(),
                            selected,
                            false,
                            cx.listener(move |this, _, _, cx| {
                                this.connector_category = cat;
                                cx.notify();
                            }),
                        )
                    })),
            )
            .child(rail_card(if filtered_catalog.is_empty() {
                vec![
                    div()
                        .px(px(14.))
                        .py(px(16.))
                        .text_size(px(theme::CAPTION))
                        .text_color(theme::text_muted())
                        .child("Loading app catalog…")
                        .into_any_element(),
                ]
            } else {
                filtered_catalog
                    .into_iter()
                    .enumerate()
                    .map(|(i, entry)| {
                        let color = provider_accent(&entry.id, &catalog);
                        let existing = connected
                            .iter()
                            .find(|c| c.provider == entry.id && !entry.allow_multiple)
                            .cloned();
                        let is_connected = existing.is_some();
                        let pid = entry.id.clone();
                        let btn_label = if entry.allow_multiple {
                            "Add server"
                        } else if is_connected {
                            "Manage"
                        } else {
                            "Connect"
                        };

                        div()
                            .w_full()
                            .px(px(14.))
                            .py(px(13.))
                            .when(i > 0, |el| {
                                el.border_t_1().border_color(theme::border_card())
                            })
                            .flex()
                            .flex_row()
                            .items_start()
                            .justify_between()
                            .gap(px(14.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .flex()
                                    .flex_row()
                                    .items_start()
                                    .gap(px(12.))
                                    .child(connector_badge(&entry.id, color, 38.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(8.))
                                                    .child(
                                                        div()
                                                            .text_size(px(theme::LABEL))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme::text_primary())
                                                            .child(entry.name.clone()),
                                                    )
                                                    .child(meta_chip(entry.category.clone()))
                                                    .when(is_connected, |el| {
                                                        el.child(status_pill(
                                                            "Connected",
                                                            theme::pr_open_green(),
                                                        ))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .line_height(px(17.))
                                                    .text_color(theme::text_secondary())
                                                    .child(entry.description.clone()),
                                            )
                                            .when(!entry.capabilities.is_empty(), |el| {
                                                el.child(
                                                    div()
                                                        .pt(px(2.))
                                                        .flex()
                                                        .flex_row()
                                                        .flex_wrap()
                                                        .gap(px(4.))
                                                        .children(
                                                            entry
                                                                .capabilities
                                                                .iter()
                                                                .take(3)
                                                                .cloned()
                                                                .map(meta_chip),
                                                        ),
                                                )
                                            }),
                                    ),
                            )
                            .child(
                                div().pt(px(4.)).child(compact_button(
                                    format!("cat-btn-{}", entry.id),
                                    btn_label,
                                    if is_connected { None } else { Some(accent) },
                                    true,
                                    cx.listener(move |this, _, window, cx| {
                                        this.open_connector_form(
                                            pid.clone(),
                                            existing.clone(),
                                            window,
                                            cx,
                                        );
                                    }),
                                )),
                            )
                            .into_any_element()
                    })
                    .collect()
            }))
    }

    fn render_connector_form(
        &mut self,
        entry: ConnectorCatalogEntry,
        accent: Hsla,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let color = provider_accent(&entry.id, &self.connector_catalog);
        let is_mcp = entry.id == "mcp";
        let supports_oauth = entry.auth_methods.iter().any(|m| m == "oauth");
        let supports_token = entry.auth_methods.iter().any(|m| m == "token" || m == "mcp_http");
        let auth_mode = self.connector_auth_mode;
        let allow_write = self.connector_form_allow_write;
        let saving = self.connector_form_saving;
        let waiting_oauth = self.connector_oauth_waiting;
        let form_err = self.connector_form_error.clone();
        let is_editing = self.connector_form_editing_id.is_some();
        let redirect_uri = self.oauth_redirect_uri.clone();
        let redirect_copy = redirect_uri.clone();
        let token_label = entry.token_label.clone();
        let is_google = is_google_provider(&entry.id);
        let google_status = self.google_oauth_status.clone();
        let google_configured = is_google
            && google_status.as_ref().is_some_and(|s| s.configured);
        let use_shared_google = google_configured && !self.connector_override_google_oauth;
        let google_source = google_status
            .as_ref()
            .map(|s| s.source.clone())
            .unwrap_or_default();
        let google_preview = google_status
            .as_ref()
            .and_then(|s| s.client_id_preview.clone())
            .unwrap_or_else(|| "Google OAuth app".into());

        let label_field = self.conn_label_field.clone();
        let mcp_url_field = self.conn_mcp_url_field.clone();
        let token_field = self.conn_token_field.clone();
        let cid_field = self.conn_client_id_field.clone();
        let csec_field = self.conn_client_secret_field.clone();
        let tenant_field = self.conn_tenant_field.clone();

        div()
            .pt(px(14.))
            .child(
                panel()
                    .p(px(16.))
                    .gap(px(12.))
                    .border_color(theme::border_subtle())
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(connector_badge(&entry.id, color, 32.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_size(px(15.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme::text_primary())
                                                    .child(if is_editing {
                                                        format!("Configure {}", entry.name)
                                                    } else {
                                                        format!("Connect {}", entry.name)
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .text_color(theme::text_muted())
                                                    .child(entry.category.clone()),
                                            ),
                                    ),
                            )
                            .child(modal_close(
                                "conn-form-close",
                                cx.listener(|this, _, _, cx| {
                                    this.close_connector_form(cx);
                                }),
                            )),
                    )
                    .child(
                        div()
                            .px(px(12.))
                            .py(px(9.))
                            .rounded(theme::radius_md())
                            .bg(theme::surface_recessed())
                            .border_1()
                            .border_color(theme::border_card())
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(theme::text_secondary())
                            .child(entry.setup_hint.clone()),
                    )
                    .when(supports_oauth && supports_token, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.))
                                .child(tab_pill(
                                    "conn-auth-oauth",
                                    "OAuth 2.0",
                                    auth_mode == ConnectorAuthMode::OAuth,
                                    false,
                                    cx.listener(|this, _, _, cx| {
                                        this.connector_auth_mode = ConnectorAuthMode::OAuth;
                                        this.connector_form_error = None;
                                        cx.notify();
                                    }),
                                ))
                                .child(tab_pill(
                                    "conn-auth-token",
                                    "Access Token / Key",
                                    auth_mode == ConnectorAuthMode::Token,
                                    false,
                                    cx.listener(|this, _, _, cx| {
                                        this.connector_auth_mode = ConnectorAuthMode::Token;
                                        this.connector_form_error = None;
                                        cx.notify();
                                    }),
                                )),
                        )
                    })
                    .when(is_mcp, |el| {
                        el.child(line_input::labeled_field("Display name", label_field))
                            .child(line_input::labeled_field("MCP Endpoint URL", mcp_url_field))
                            .child(line_input::labeled_field(
                                "Bearer token (optional)",
                                token_field.clone(),
                            ))
                    })
                    .when(!is_mcp && auth_mode == ConnectorAuthMode::Token, |el| {
                        el.child(line_input::labeled_field(
                            if is_editing {
                                "New token (leave blank to keep current)"
                            } else {
                                token_label.as_str()
                            },
                            token_field.clone(),
                        ))
                        .when(entry.id == "outlook", |el| {
                            el.child(line_input::labeled_field(
                                "Tenant ID (optional, defaults to 'common')",
                                tenant_field.clone(),
                            ))
                        })
                    })
                    .when(!is_mcp && auth_mode == ConnectorAuthMode::OAuth, |el| {
                        el.child(
                            div()
                                .px(px(12.))
                                .py(px(8.))
                                .rounded(theme::radius_md())
                                .bg(theme::surface_recessed())
                                .border_1()
                                .border_color(theme::border_card())
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.))
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(theme::text_muted())
                                                .child("OAuth Redirect URI"),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(12.))
                                                .text_color(theme::code_chip_text())
                                                .child(redirect_uri),
                                        ),
                                )
                                .child(compact_button(
                                    "conn-copy-redirect",
                                    "Copy",
                                    None,
                                    true,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            redirect_copy.clone(),
                                        ));
                                        this.show_toast("Redirect URI copied", cx);
                                    }),
                                )),
                        )
                        .when(use_shared_google, |el| {
                            let is_saved = google_source == "saved";
                            el.child(
                                div()
                                    .px(px(12.))
                                    .py(px(9.))
                                    .rounded(theme::radius_md())
                                    .bg(theme::pr_open_green().opacity(0.08))
                                    .border_1()
                                    .border_color(theme::pr_open_green().opacity(0.24))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(6.))
                                                    .child(
                                                        div()
                                                            .text_size(px(12.5))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme::text_primary())
                                                            .child("Using shared Google OAuth app"),
                                                    )
                                                    .child(status_pill(
                                                        if is_saved { "Saved" } else { "Env" },
                                                        theme::pr_open_green(),
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(11.5))
                                                    .text_color(theme::text_secondary())
                                                    .child(google_preview.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(compact_button(
                                                "conn-google-change",
                                                "Change",
                                                None,
                                                true,
                                                cx.listener(|this, _, window, cx| {
                                                    this.connector_override_google_oauth = true;
                                                    let focus = this
                                                        .conn_client_id_field
                                                        .read(cx)
                                                        .focus_handle(cx);
                                                    window.focus(&focus, cx);
                                                    cx.notify();
                                                }),
                                            ))
                                            .when(is_saved, |el| {
                                                el.child(danger_button(
                                                    "conn-google-clear",
                                                    "Clear",
                                                    cx.listener(|this, _, _, cx| {
                                                        this.clear_saved_google_oauth(cx);
                                                    }),
                                                ))
                                            }),
                                    ),
                            )
                        })
                        .when(!use_shared_google, |el| {
                            el.when(is_google, |el| {
                                el.child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(theme::text_muted())
                                        .child("Saved once on the server and reused automatically for Gmail, Google Calendar, and Google Drive."),
                                )
                            })
                            .child(line_input::labeled_field("Client ID", cid_field))
                            .child(line_input::labeled_field("Client Secret", csec_field))
                            .when(is_google, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .justify_end()
                                        .gap(px(6.))
                                        .when(google_configured, |el| {
                                            el.child(compact_button(
                                                "conn-google-cancel-change",
                                                "Use saved",
                                                None,
                                                true,
                                                cx.listener(|this, _, _, cx| {
                                                    this.connector_override_google_oauth = false;
                                                    cx.notify();
                                                }),
                                            ))
                                        })
                                        .child(compact_button(
                                            "conn-google-save-only",
                                            "Save for all Google apps",
                                            None,
                                            !saving,
                                            cx.listener(|this, _, _, cx| {
                                                this.save_google_oauth_only(cx);
                                            }),
                                        )),
                                )
                            })
                        })
                        .when(entry.id == "outlook", |el| {
                            el.child(line_input::labeled_field(
                                "Tenant ID (optional, defaults to 'common')",
                                tenant_field,
                            ))
                        })
                    })
                    .when(entry.supports_write, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .pt(px(2.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme::text_primary())
                                                .child("Allow write actions"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(theme::text_muted())
                                                .child(if entry.write_capabilities.is_empty() {
                                                    "Let bots perform write operations".into()
                                                } else {
                                                    entry.write_capabilities.join(" · ")
                                                }),
                                        ),
                                )
                                .child(toggle_switch(
                                    "conn-form-write",
                                    allow_write,
                                    accent,
                                    cx.listener(|this, _, _, cx| {
                                        this.connector_form_allow_write =
                                            !this.connector_form_allow_write;
                                        cx.notify();
                                    }),
                                )),
                        )
                    })
                    .when(waiting_oauth, |el| {
                        el.child(
                            div()
                                .px(px(12.))
                                .py(px(8.))
                                .rounded(theme::radius_md())
                                .bg(accent.opacity(0.14))
                                .text_size(px(12.5))
                                .text_color(theme::text_primary())
                                .child("Waiting for browser authorization…"),
                        )
                    })
                    .when_some(form_err, |el, msg| {
                        el.child(
                            div()
                                .px(px(12.))
                                .py(px(8.))
                                .rounded(theme::radius_md())
                                .bg(theme::danger_bg())
                                .text_size(px(12.5))
                                .text_color(theme::danger_text())
                                .child(msg),
                        )
                    })
                    .child(
                        div()
                            .w_full()
                            .pt(px(2.))
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(px(8.))
                            .child(compact_button(
                                "conn-form-cancel",
                                "Cancel",
                                None,
                                true,
                                cx.listener(|this, _, _, cx| {
                                    this.close_connector_form(cx);
                                }),
                            ))
                            .when(!is_mcp && auth_mode == ConnectorAuthMode::OAuth, |el| {
                                el.child(compact_button(
                                    "conn-form-oauth",
                                    if saving {
                                        "Opening…"
                                    } else {
                                        "Continue in browser"
                                    },
                                    Some(accent),
                                    !saving,
                                    cx.listener(|this, _, _, cx| {
                                        this.start_connector_oauth_flow(cx);
                                    }),
                                ))
                            })
                            .when(is_mcp || auth_mode == ConnectorAuthMode::Token, |el| {
                                el.child(compact_button(
                                    "conn-form-save",
                                    if saving {
                                        "Verifying…"
                                    } else if is_editing {
                                        "Save & verify"
                                    } else {
                                        "Connect & verify"
                                    },
                                    Some(accent),
                                    !saving,
                                    cx.listener(|this, _, _, cx| {
                                        this.submit_connector_form(cx);
                                    }),
                                ))
                            }),
                    ),
            )
    }

    // -----------------------------------------------------------------------
    // Bot profile → Connectors tab
    // -----------------------------------------------------------------------
    pub(crate) fn render_bot_connectors_tab(
        &mut self,
        accent: Hsla,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let catalog = self.connector_catalog.clone();
        let connected = self.connectors.clone();

        div()
            .flex()
            .flex_col()
            .child(settings_group_title("Connected apps for this bot"))
            .child(rail_card(if connected.is_empty() {
                vec![
                    div()
                        .w_full()
                        .px(px(16.))
                        .py(px(16.))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .child(
                            div()
                                .text_size(px(theme::CAPTION))
                                .text_color(theme::text_muted())
                                .child("No apps connected yet. Connect Gmail, GitHub, and more in Settings."),
                        )
                        .child(compact_button(
                            "bp-open-connectors",
                            "Open Connectors",
                            Some(accent),
                            true,
                            cx.listener(|this, _, window, cx| {
                                this.open_connectors_settings(window, cx);
                            }),
                        ))
                        .into_any_element(),
                ]
            } else {
                connected
                    .iter()
                    .enumerate()
                    .map(|(i, conn)| {
                        let color = provider_accent(&conn.provider, &catalog);
                        let cid = conn.id.clone();
                        let cur = conn.enabled_for_bot;
                        let mode = if conn.allow_write && conn.supports_write {
                            "Read & write"
                        } else {
                            "Read-only"
                        };
                        let acct = conn
                            .account_label
                            .as_deref()
                            .map(|a| format!("{a} · {mode}"))
                            .unwrap_or_else(|| mode.into());

                        div()
                            .w_full()
                            .px(px(14.))
                            .py(px(12.))
                            .when(i > 0, |el| {
                                el.border_t_1().border_color(theme::border_card())
                            })
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(connector_badge(&conn.provider, color, 32.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .flex()
                                            .flex_col()
                                            .gap(px(1.))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(theme::LABEL))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme::text_primary())
                                                    .child(conn.label.clone()),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(12.))
                                                    .text_color(theme::text_secondary())
                                                    .child(acct),
                                            ),
                                    ),
                            )
                            .child(toggle_switch(
                                format!("bp-conn-{}", conn.id),
                                cur && conn.enabled,
                                accent,
                                cx.listener(move |this, _, _, cx| {
                                    this.toggle_bot_connector(cid.clone(), !cur, cx);
                                }),
                            ))
                            .into_any_element()
                    })
                    .collect()
            }))
            .child(
                div().pt(px(12.)).flex().justify_end().child(compact_button(
                    "bp-manage-connectors",
                    "Manage apps in Settings",
                    None,
                    true,
                    cx.listener(|this, _, window, cx| {
                        this.open_connectors_settings(window, cx);
                    }),
                )),
            )
    }
}
