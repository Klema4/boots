//! Models that answer through the server: its own list and personal keys.

use crate::a11y::{Control, Role};
use super::{BootsApp, Provider, Status, provider_action, runtime};
use crate::{
    icons::{self, IconName},
    line_input::LineInput,
    theme,
    widgets::{compact_button, error_notice, panel, settings_group_title, toggle_switch},
};
use boots_client::providers::{ChatRoute, Providers};
use gpui::{Context, Entity, Focusable, Hsla, div, prelude::*, px};
use std::collections::HashMap;

pub(crate) struct RouterUi {
    pub(crate) info: Option<Providers>,
    pub(super) catalog: Vec<String>,
    pub(super) search: Entity<LineInput>,
    pub(super) error: Option<&'static str>,
    pub(super) expanded: Option<String>,
    pub(super) accounts: HashMap<String, Result<Vec<String>, ()>>,
    provider: String,
    choosing: bool,
    tools: bool,
    provider_search: Entity<LineInput>,
    endpoint: Entity<LineInput>,
    label: Entity<LineInput>,
    secret: Entity<LineInput>,
    filter: Entity<LineInput>,
    draft: Vec<String>,
    limited: bool,
    saving: bool,
    request: u64,
    removing: Option<String>,
}

impl RouterUi {
    pub fn new(cx: &mut Context<BootsApp>) -> Self {
        let label = cx.new(|cx| LineInput::new("", "Connection name", cx));
        let secret = cx.new(|cx| LineInput::password("API key or access token", cx));
        let provider_search = cx.new(|cx| LineInput::search("Search providers", cx));
        let endpoint = cx.new(|cx| LineInput::new("", "https://api.example.com/v1", cx));
        let search = cx.new(|cx| LineInput::search("Search models", cx));
        let filter = cx.new(|cx| LineInput::search("Search OpenRouter", cx));
        for input in [
            &label,
            &secret,
            &search,
            &filter,
            &provider_search,
            &endpoint,
        ] {
            cx.observe(input, |_, _, cx| cx.notify()).detach();
        }
        Self {
            accounts: HashMap::new(),
            provider: "openrouter".into(),
            choosing: false,
            tools: true,
            provider_search,
            endpoint,
            label,
            secret,
            search,
            filter,
            info: None,
            error: None,
            expanded: None,
            catalog: vec![],
            draft: vec![],
            limited: false,
            saving: false,
            request: 0,
            removing: None,
        }
    }

    pub fn allowed(&self, id: &str) -> bool {
        self.info
            .as_ref()
            .is_none_or(|i| i.allowed_models.is_empty() || i.allowed_models.iter().any(|m| m == id))
    }
}

enum Update {
    Add,
    Remove(String),
    Policy(Vec<String>),
}

fn note(text: impl Into<gpui::SharedString>) -> gpui::Div {
    div()
        .text_size(px(theme::CAPTION))
        .line_height(px(18.))
        .text_color(theme::text_secondary())
        .child(text.into())
}

fn provider_error(status: Option<reqwest::StatusCode>) -> &'static str {
    use reqwest::StatusCode;
    match status {
        Some(StatusCode::NOT_FOUND) => "Personal providers need Boots server 0.2.0 or later. Update the server, then retry.",
        Some(StatusCode::UNAUTHORIZED) => "Your session expired. Pair this device again to load providers.",
        Some(StatusCode::FORBIDDEN) => "Access denied. Check your account permissions with the server owner.",
        _ => "Couldn’t load providers. Check your connection to the Boots server and retry.",
    }
}

pub(super) fn search_box(field: &Entity<LineInput>) -> gpui::Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .rounded(px(9.))
        .bg(theme::surface_recessed())
        .child(icons::icon(IconName::Search, 16., theme::text_secondary()))
        .child(div().min_w(px(0.)).flex_1().child(field.clone()))
}

pub(super) fn matches_query(model: &str, query: &str) -> bool {
    let model = model.to_ascii_lowercase();
    query
        .split_whitespace()
        .all(|word| model.contains(&word.to_ascii_lowercase()))
}

impl BootsApp {
    pub(crate) fn router_selection(&self) -> Option<&ChatRoute> {
        self.prefs.routes.get(self.provider_choice()?)
    }

    pub(crate) fn sync_phone_providers(&mut self) {
        let (Some(creds), Ok(client)) = (&self.creds, self.client()) else {
            return;
        };
        let enabled = self
            .prefs
            .phone_providers
            .get(&creds.paired_at)
            .cloned()
            .unwrap_or_default();
        let settings = &mut self.provider_settings;
        settings.choices.send_replace(self.prefs.providers.clone());
        settings.relays.retain(|p, _| enabled.contains(p));
        for p in enabled {
            settings.relays.entry(p).or_insert_with(|| {
                runtime::phone_provider(client.clone(), p, settings.choices.subscribe())
            });
        }
    }

    fn toggle_phone(&mut self, provider: Provider, cx: &mut Context<Self>) {
        let Some(creds) = self.creds.as_ref() else {
            return;
        };
        let enabled = self
            .prefs
            .phone_providers
            .entry(creds.paired_at.clone())
            .or_default();
        if enabled.contains(&provider) {
            enabled.retain(|p| *p != provider);
        } else {
            enabled.push(provider);
        }
        self.prefs.save();
        self.sync_phone_providers();
        cx.notify();
    }

    pub(super) fn phone_settings(&self, accent: Hsla, cx: &Context<Self>) -> impl IntoElement {
        let settings = &self.provider_settings;
        let mut rows = panel()
            .text_color(theme::text_primary())
            .p(px(14.))
            .gap(px(10.));
        let mut any = false;
        for provider in Provider::ALL {
            let enabled = settings.relays.contains_key(&provider);
            if !enabled && !matches!(settings.status.get(&provider), Some(Status::Ready(_))) {
                continue;
            }
            any = true;
            rows = rows.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(icons::icon(
                        super::mark(Some(provider)),
                        18.,
                        theme::text_primary(),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(theme::LABEL))
                            .child(provider.label()),
                    )
                    .child(toggle_switch(
                        format!("phone-{provider:?}"),
                        provider.label(),
                        enabled,
                        accent,
                        cx.listener(move |app, _, _, cx| app.toggle_phone(provider, cx)),
                    )),
            );
        }
        div().flex().flex_col().when(any, |el| el
            .child(settings_group_title("Use on my phone"))
            .child(rows.child(note("Keep Boots open on this computer. Your paired devices can use these accounts for your messages. Enable only on a server you trust."))))
    }

    pub(super) fn load_key_catalog(&mut self, id: &str, cx: &mut Context<Self>) {
        let (Some(creds), Ok(client)) = (&self.creds, self.client()) else {
            return;
        };
        let ui = &mut self.provider_settings.router;
        if !ui
            .info
            .iter()
            .flat_map(|i| &i.keys)
            .any(|k| k.id == id && k.provider != "openrouter")
        {
            return;
        }
        let account = creds.paired_at.clone();
        let request = ui.request;
        let id = id.to_owned();
        ui.accounts.remove(&id);
        cx.spawn(async move |this, cx| {
            let key = id.clone();
            let result = runtime::run(async move { client.key_models(&key).await }).await;
            let _ = this.update(cx, |app, cx| {
                let ui = &mut app.provider_settings.router;
                if app.creds.as_ref().map(|c| &c.paired_at) == Some(&account)
                    && ui.request == request
                {
                    ui.accounts.insert(id, result.map_err(|_| ()));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn refresh_router(&mut self, editing: bool, cx: &mut Context<Self>) {
        let (Some(creds), Ok(client)) = (&self.creds, self.client()) else {
            return;
        };
        let account = creds.paired_at.clone();
        let admin = self.admin() && editing;
        let ui = &mut self.provider_settings.router;
        ui.request += 1;
        let request = ui.request;
        ui.error = None;
        if editing {
            ui.removing = None;
            ui.choosing = false;
            ui.filter.update(cx, |f, cx| f.clear(cx));
            ui.secret.update(cx, |f, cx| f.clear(cx));
        }
        cx.spawn(async move |this, cx| {
            let api = client.clone();
            let result = runtime::run(async move { api.providers().await }).await;
            let load = this.update(cx, |app, cx| {
                let ui = &mut app.provider_settings.router;
                if app.creds.as_ref().map(|c| &c.paired_at) != Some(&account)
                    || ui.request != request
                {
                    return None;
                }
                let info = match result {
                    Ok(info) => info,
                    Err(error) => {
                        ui.info = None;
                        ui.error = Some(provider_error(
                            error.downcast_ref::<reqwest::Error>().and_then(reqwest::Error::status),
                        ));
                        cx.notify();
                        return None;
                    }
                };
                if editing {
                    ui.draft = info.allowed_models.clone();
                    ui.limited = !ui.draft.is_empty();
                }
                let full = admin || info.keys.iter().any(|k| k.provider == "openrouter");
                let need = (editing || app.provider_settings.picker.open) && (full || (info.server && info.allowed_models.is_empty()));
                if !need {
                    ui.catalog.clear();
                }
                ui.accounts
                    .retain(|id, _| info.keys.iter().any(|key| &key.id == id));
                ui.info = Some(info);
                if let Some(id) = ui.expanded.clone()
                    && app.provider_settings.picker.open
                {
                    app.load_key_catalog(&id, cx);
                }
                cx.notify();
                need.then_some(full)
            });
            let Ok(Some(full)) = load else { return };
            let result = runtime::run(async move { client.catalog_models(full).await }).await;
            let _ = this.update(cx, |app, cx| {
                let ui = &mut app.provider_settings.router;
                if app.creds.as_ref().map(|c| &c.paired_at) != Some(&account)
                    || ui.request != request
                {
                    return;
                }
                match result {
                    Ok(models) => ui.catalog = models,
                    Err(_) => ui.error = Some("OpenRouter catalog unavailable. Try Refresh."),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn update_router(&mut self, change: Update, cx: &mut Context<Self>) {
        let (Some(creds), Ok(client)) = (&self.creds, self.client()) else {
            return;
        };
        let account = creds.paired_at.clone();
        let ui = &mut self.provider_settings.router;
        if ui.saving {
            return;
        }
        ui.saving = true;
        let added = matches!(change, Update::Add);
        let label = ui.label.read(cx).text();
        let secret = if added {
            ui.secret.read(cx).text()
        } else {
            String::new()
        };
        let policy = matches!(change, Update::Policy(_));
        let provider = ui.provider.clone();
        let tools = ui.tools;
        let base = ui
            .info
            .iter()
            .flat_map(|i| &i.api)
            .any(|p| p.id == provider && p.custom)
            .then(|| ui.endpoint.read(cx).text().trim().to_owned());
        if added {
            ui.secret.update(cx, |field, cx| field.clear(cx));
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move {
                match change {
                    Update::Add => {
                        client
                            .connect_provider(
                                &provider,
                                label.trim(),
                                secret.trim(),
                                base.as_deref(),
                                tools,
                            )
                            .await
                    }
                    Update::Remove(id) => client.remove_model_key(&id).await,
                    Update::Policy(ids) => client.allow_models(&ids).await,
                }
            })
            .await;
            let _ = this.update(cx, |app, cx| {
                if app.creds.as_ref().map(|c| &c.paired_at) != Some(&account) {
                    return;
                }
                let ui = &mut app.provider_settings.router;
                ui.saving = false;
                match result {
                    Ok(()) => {
                        if added {
                            ui.label.update(cx, |f, cx| f.clear(cx));
                            ui.endpoint.update(cx, |f, cx| f.clear(cx));
                        }
                        app.refresh_router(true, cx);
                        if policy {
                            app.fetch_model_settings(cx);
                        }
                        app.show_toast(
                            if policy {
                                "Server models saved"
                            } else if added {
                                "Connected · Choose a model in your chat"
                            } else {
                                "Connection removed"
                            },
                            cx,
                        );
                    }
                    Err(e) => app.show_error(e.to_string(), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn router_settings(&self, accent: Hsla, cx: &Context<Self>) -> impl IntoElement {
        let ui = &self.provider_settings.router;
        let section = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .child(settings_group_title("Personal model providers"));
        // An unavailable provider directory is different from an empty search.
        // Don't ask for a secret when there is no provider to save it to.
        if ui.info.as_ref().is_none_or(|info| info.api.is_empty()) {
            let error = if ui.info.is_some() {
                Some("Update your Boots server to connect personal providers.")
            } else {
                ui.error
            };
            return section.child(match error {
                Some(reason) => error_notice(reason).child(provider_action(
                    "retry-providers",
                    IconName::Refresh,
                    "Retry",
                    cx.listener(|app, _, _, cx| {
                        app.refresh_router(true, cx);
                        cx.notify();
                    }),
                )),
                None => note("Loading providers…").p(px(12.)),
            });
        }
        let mut keys = panel().text_color(theme::text_primary()).p(px(14.)).gap(px(10.))
            .child(note("Keys are encrypted on your Boots server. Use a server you trust. Choose a key in a private chat to send context and tool results to that provider."));
        for (info, key) in ui
            .info
            .iter()
            .flat_map(|i| i.keys.iter().map(move |k| (i, k)))
        {
            let id = key.id.clone();
            let confirm = ui.removing.as_ref() == Some(&id);
            keys = keys.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(icons::icon(IconName::Lock, 17., theme::text_secondary()))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(theme::LABEL))
                            .child(format!(
                                "{} · {}",
                                info.provider_name(&key.provider),
                                key.label
                            )),
                    )
                    .when(confirm, |el| {
                        el.child(provider_action(
                            "cancel-key",
                            IconName::X,
                            "Cancel",
                            cx.listener(|app, _, _, cx| {
                                app.provider_settings.router.removing = None;
                                cx.notify();
                            }),
                        ))
                    })
                    .child(compact_button(
                        format!("remove-key-{id}"),
                        if confirm { "Remove?" } else { "Remove" },
                        None,
                        !ui.saving,
                        cx.listener(move |app, _, _, cx| {
                            if confirm {
                                app.update_router(Update::Remove(id.clone()), cx);
                            } else {
                                app.provider_settings.router.removing = Some(id.clone());
                                cx.notify();
                            }
                        }),
                    )),
            );
        }
        let provider = ui
            .info
            .iter()
            .flat_map(|i| &i.api)
            .find(|p| p.id == ui.provider);
        let custom = provider.is_some_and(|p| p.custom);
        let anonymous = ui.provider == "kilo-free";
        let secure = anonymous
            || self
                .creds
                .as_ref()
                .is_some_and(|c| boots_client::providers::can_save_model_key(&c.base_url));
        let valid = provider.is_some()
            && secure
            && (1..=48).contains(&ui.label.read(cx).content.trim().chars().count())
            && (anonymous || (12..=4096).contains(&ui.secret.read(cx).content.trim().len()))
            && (!custom || ui.endpoint.read(cx).content.trim().starts_with("https://"));
        keys = keys.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(note("Provider"))
                .child(compact_button(
                    "choose-api",
                    provider.map_or("Choose provider", |p| &p.name).to_owned(),
                    None,
                    !ui.saving,
                    cx.listener(|app, _, window, cx| {
                        let ui = &mut app.provider_settings.router;
                        ui.choosing = !ui.choosing;
                        ui.provider_search.update(cx, |f, cx| f.clear(cx));
                        if ui.choosing {
                            window.focus(&ui.provider_search.read(cx).focus_handle(cx), cx);
                        }
                        cx.notify();
                    }),
                )),
        );
        if ui.choosing {
            let query = ui.provider_search.read(cx).text();
            let mut rows = div()
                .id("provider-list")
                .flex()
                .flex_col()
                .max_h(px(198.))
                .overflow_y_scroll()
                .on_scroll(|_, _, cx| cx.stop_propagation());
            let mut matching = ui
                .info
                .iter()
                .flat_map(|i| &i.api)
                .filter(|p| matches_query(&format!("{} {}", p.id, p.name), &query))
                .peekable();
            if matching.peek().is_none() {
                rows = rows.child(note("No matching providers").p(px(8.)));
            }
            for p in matching {
                let id = p.id.clone();
                let selected = id == ui.provider;
                rows = rows.child(
                    div()
                        .id(format!("api-{id}"))
                        .choice(Role::MenuItemRadio, p.name.clone(), selected)
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_between()
                        .h(px(32.))
                        .px(px(9.))
                        .rounded(px(7.))
                        .text_size(px(theme::LABEL))
                        .cursor_pointer()
                        .child(p.name.clone())
                        .when(selected, |el| {
                            el.bg(theme::elevated()).child(icons::icon(
                                IconName::Check,
                                16.,
                                theme::text_primary(),
                            ))
                        })
                        .hover(|s| s.bg(theme::surface_card_hover()))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            let ui = &mut app.provider_settings.router;
                            ui.choosing = false;
                            if ui.provider != id {
                                ui.provider = id.clone();
                                ui.tools = !matches!(id.as_str(), "sonar" | "kilo-free");
                                ui.secret.update(cx, |f, cx| f.clear(cx));
                                ui.endpoint.update(cx, |f, cx| f.clear(cx));
                            }
                            cx.notify();
                        })),
                );
            }
            keys = keys.child(search_box(&ui.provider_search)).child(rows);
        }
        if let Some(p) = provider {
            keys = keys.child(note(p.hint.clone()));
        }
        let block = section
            .child(
                keys.when(!secure && !ui.choosing, |el| el.child(error_notice(
                    "Save keys over HTTPS or on the computer running your Boots server. You can still select saved connections or use Kilo Free."
                )))
                    .when(secure && custom, |el| el.child(ui.endpoint.clone()))
                    .child(ui.label.clone())
                    .when(secure && !anonymous, |el| el.child(ui.secret.clone()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .when(ui.provider != "sonar", |el| {
                                el.child(toggle_switch(
                                    "api-tools",
                                    "Use tools",
                                    ui.tools,
                                    accent,
                                    cx.listener(|app, _, _, cx| {
                                        let ui = &mut app.provider_settings.router;
                                        ui.tools = !ui.tools;
                                        cx.notify();
                                    }),
                                ))
                                .child(note("Use Boots tools"))
                            })
                            .child(div().flex_1())
                            .child(compact_button(
                                "add-key",
                                if anonymous { "Connect" } else { "Save key" },
                                Some(accent),
                                valid && !ui.saving && !ui.choosing,
                                cx.listener(|app, _, _, cx| app.update_router(Update::Add, cx)),
                            )),
                    ),
            )
            .when_some(ui.error, |el, error| el.child(error_notice(error).mt(px(8.))));
        if !self.admin() || !ui.info.as_ref().is_some_and(|i| i.server) {
            return block;
        }
        let mut policy = panel()
            .text_color(theme::text_primary())
            .p(px(14.))
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(theme::LABEL))
                            .child("Limit server models"),
                    )
                    .child(toggle_switch(
                        "limit-models",
                        "Limit server models",
                        ui.limited,
                        accent,
                        cx.listener(|app, _, _, cx| {
                            let ui = &mut app.provider_settings.router;
                            ui.limited = !ui.limited;
                            cx.notify();
                        }),
                    )),
            );
        if ui.limited {
            policy = policy.child(note(format!("{} selected. Only these models can use the server key. The first is the fallback if the default is excluded.",ui.draft.len())))
                .child(search_box(&ui.filter));
            let query = ui.filter.read(cx).text();
            let mut rows = div()
                .id("allowed-models")
                .max_h(px(202.))
                .overflow_y_scroll()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .flex()
                .flex_col()
                .gap(px(2.));
            let mut matching = ui
                .draft
                .iter()
                .chain(ui.catalog.iter().filter(|m| !ui.draft.contains(m)))
                .filter(|m| matches_query(m, &query))
                .peekable();
            if matching.peek().is_none() {
                rows = rows.child(
                    note(if ui.catalog.is_empty() && ui.error.is_none() {
                        "Loading models…"
                    } else {
                        "No matching models"
                    })
                    .p(px(8.)),
                );
            }
            for id in matching {
                let selected = ui.draft.contains(id);
                let id = id.clone();
                rows = rows.child(
                    div()
                        .id(format!("allow-{id}"))
                        .choice(Role::CheckBox, id.clone(), selected)
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .px(px(8.))
                        .h(px(32.))
                        .rounded(px(7.))
                        .cursor_pointer()
                        .when(selected, |el| el.bg(theme::elevated()))
                        .hover(|s| s.bg(theme::surface_card_hover()))
                        .child(
                            div()
                                .flex_1()
                                .truncate()
                                .text_size(px(theme::LABEL))
                                .child(id.clone()),
                        )
                        .when(selected, |el| {
                            el.child(icons::icon(IconName::Check, 16., theme::text_primary()))
                        })
                        .on_click(cx.listener(move |app, _, _, cx| {
                            let draft = &mut app.provider_settings.router.draft;
                            if selected {
                                draft.retain(|m| m != &id);
                            } else {
                                draft.push(id.clone());
                            }
                            cx.notify();
                        })),
                );
            }
            policy = policy.child(rows);
        } else {
            policy = policy.child(note(
                "Everyone can choose any OpenRouter model with server credits.",
            ));
        }
        let ids = if ui.limited {
            ui.draft.clone()
        } else {
            Vec::new()
        };
        let changed = ui.info.as_ref().is_some_and(|i| i.allowed_models != ids);
        block
            .child(settings_group_title("Server OpenRouter"))
            .child(
                policy.child(div().flex().justify_end().child(compact_button(
                    "save-policy",
                    if ui.limited {
                        "Save access"
                    } else {
                        "Allow all models"
                    },
                    Some(accent),
                    changed && !ui.saving && (!ui.limited || !ids.is_empty()),
                    cx.listener(move |app, _, _, cx| {
                        app.update_router(Update::Policy(ids.clone()), cx)
                    }),
                ))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::StatusCode;

    #[test]
    fn distinguishes_an_old_server_from_authentication_and_network_failures() {
        let missing = provider_error(Some(StatusCode::NOT_FOUND));
        assert!(missing.contains("Update the server"));
        assert_ne!(missing, provider_error(None));
        assert_ne!(missing, provider_error(Some(StatusCode::UNAUTHORIZED)));
        assert_ne!(missing, provider_error(Some(StatusCode::FORBIDDEN)));
        assert!(matches_query("openrouter OpenRouter", "OpenRouter"));
        assert!(!matches_query("openrouter OpenRouter", "nonexistent"));
    }
}
