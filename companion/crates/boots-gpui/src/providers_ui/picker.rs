//! The menu with models above the message field.

use crate::a11y::{Control, Role};
use super::{BootsApp, Provider, SettingsTab, Status, mark, provider_action, runtime};
use crate::{
    icons::{self, IconName},
    motion::Frame,
    providers::Model,
    theme,
};
use boots_client::providers::ChatRoute;
use gpui::{AnyElement, Context, Focusable, FontWeight, Window, div, prelude::*, px};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

#[derive(Default)]
pub(crate) struct Picker {
    pub open: bool,
    pub expanded: Option<(Provider, String)>,
    scroll: gpui::ScrollHandle,
    catalogs: HashMap<Provider, Catalog>,
    collapsed: HashSet<Provider>,
}

enum Catalog {
    Loading,
    Missing,
    SignedOut,
    Failed(String),
    Ready(Vec<Model>, Instant),
}

impl Picker {
    pub(super) fn invalidate(&mut self, provider: Provider) {
        self.catalogs.remove(&provider);
    }
}

impl BootsApp {
    pub(crate) fn provider_button(&self, cx: &Context<Self>) -> AnyElement {
        let active = self.desktop_selection().map(|s| s.provider);
        let open = self.provider_settings.picker.open;
        div()
            .id("chat-provider")
            .flex_shrink_0()
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .when(open, |el| el.bg(theme::hover_strong()))
            .when(!self.streaming, |el| {
                el.cursor_pointer()
                    .icon_button("Choose a model")
                    .aria_expanded(open)
                    .hover(|s| s.bg(theme::hover_strong()))
                    .on_click(cx.listener(|app, _, _, cx| app.toggle_picker(cx)))
            })
            .child(icons::icon(
                if self.needs_provider() {
                    IconName::Settings
                } else if matches!(self.router_selection(), Some(ChatRoute::Personal { .. })) {
                    IconName::Lock
                } else {
                    mark(active)
                },
                19.,
                if self.streaming {
                    theme::text_muted()
                } else {
                    theme::control_icon()
                },
            ))
            .into_any_element()
    }

    pub(crate) fn toggle_picker(&mut self, cx: &mut Context<Self>) {
        let opening = !self.provider_settings.picker.open;
        self.prepare_modal();
        self.provider_settings.picker.open = opening;
        if opening {
            self.provider_settings
                .picker
                .scroll
                .scroll_to_top_of_item(0);
            self.refresh_router(false, cx);
            let expanded = match self.router_selection() {
                Some(ChatRoute::Personal { key_id, .. }) => Some(key_id.clone()),
                Some(ChatRoute::Server { .. }) => Some("server".into()),
                _ => None,
            };
            let ui = &mut self.provider_settings.router;
            ui.search.update(cx, |f, cx| f.clear(cx));
            ui.expanded = expanded;
        }
        if opening && self.selected_bot().is_some() {
            self.provider_settings.picker.collapsed.clear();
            self.provider_settings.picker.expanded = None;

            for provider in Provider::ALL {
                // Keep rapid reopenings stable. Failed loads and signed-out
                // providers are rechecked every time, including after login.
                if !matches!(self.provider_settings.picker.catalogs.get(&provider),
                    Some(Catalog::Ready(_, fetched)) if fetched.elapsed() < Duration::from_secs(60))
                {
                    self.load_catalog(provider, cx);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn load_catalog(&mut self, provider: Provider, cx: &mut Context<Self>) {
        let catalogs = &mut self.provider_settings.picker.catalogs;
        if matches!(catalogs.get(&provider), Some(Catalog::Loading)) {
            return;
        }
        catalogs.insert(provider, Catalog::Loading);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let catalog = runtime::run(async move {
                Ok(match provider.status().await {
                    Status::Missing => Catalog::Missing,
                    Status::SignedOut => Catalog::SignedOut,
                    Status::Failed(reason) => Catalog::Failed(reason.into()),
                    Status::Ready(_) => {
                        let models = match provider.models().await {
                            Ok(models) => models,
                            Err(_) => {
                                tokio::time::sleep(Duration::from_millis(650)).await;
                                provider.models().await?
                            }
                        };
                        Catalog::Ready(models, Instant::now())
                    }
                    _ => Catalog::Failed("Sign-in check incomplete".into()),
                })
            })
            .await
            .unwrap_or_else(|error| {
                // Don't print CLI stdout/stderr. These diagnostics are from our
                // parser, process exit status or OS, never the account payload.
                eprintln!("{} model list: {error:#}", provider.label());
                let message = if error.is::<tokio::time::error::Elapsed>() {
                    "Model list timed out".into()
                } else if let Some(io) = error.downcast_ref::<std::io::Error>() {
                    format!("CLI error: {}", io.kind())
                } else if error.is::<serde_json::Error>() {
                    "Invalid model list".into()
                } else {
                    error.to_string()
                };
                Catalog::Failed(message)
            });
            let _ = this.update(cx, |app, cx| {
                let catalogs = &mut app.provider_settings.picker.catalogs;
                if matches!(catalogs.get(&provider), Some(Catalog::Loading)) {
                    catalogs.insert(provider, catalog);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn provider_action(&mut self, provider: Provider, cx: &mut Context<Self>) {
        match self.provider_settings.picker.catalogs.get(&provider) {
            Some(Catalog::SignedOut) => self.check_provider(provider, true, cx),
            Some(Catalog::Missing) => cx.open_url(provider.install_url()),
            Some(Catalog::Failed(_)) => self.load_catalog(provider, cx),
            _ => {}
        }
    }

    fn pick_route(&mut self, route: &ChatRoute, window: &mut Window, cx: &mut Context<Self>) {
        if self.streaming || !self.provider_settings.picker.open {
            return;
        }
        self.provider_settings.picker.open = false;
        let Some(id) = self.selected_bot_id.clone() else {
            self.show_toast("Create or select a bot to choose its chat model.", cx);
            return;
        };
        self.prefs.select_route(id, route.clone());
        self.remember_provider();
        window.focus(&self.composer_field.read(cx).focus_handle(cx), cx);
        self.show_toast(format!("Selected {}", self.effective_chat_model()), cx);
    }

    fn pick_model(
        &mut self,
        provider: Option<Provider>,
        id: String,
        effort: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.streaming || !self.provider_settings.picker.open {
            return;
        }
        self.save_provider(provider, id, effort, cx);
        self.provider_settings.picker.open = false;
        window.focus(&self.composer_field.read(cx).focus_handle(cx), cx);
        cx.notify();
    }

    pub(crate) fn model_picker(&self, frame: Frame, cx: &Context<Self>) -> impl IntoElement {
        let active = self.desktop_selection();
        let private = self.selected_bot().is_some_and(|b| b.owned && !b.shared);
        let mut list = div()
            .id("chat-model-list")
            .track_scroll(&self.provider_settings.picker.scroll)
            .max_h(px(7. * 35. - 2.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.));

        let ui = &self.provider_settings.router;
        let mut available = false;
        let selection = self.router_selection();
        if let Some(info) = &ui.info {
            let query = ui.search.read(cx).text();
            let server = info.server.then_some((
                "server".to_string(),
                "Server OpenRouter".to_string(),
                "openrouter",
            ));
            let keys = info.keys.iter().filter(|_| private).map(|key| {
                (
                    key.id.clone(),
                    format!("{} · {}", info.provider_name(&key.provider), key.label),
                    key.provider.as_str(),
                )
            });
            for (source, label, provider) in server.into_iter().chain(keys) {
                available = true;
                let is_server = source == "server";
                let separate_catalog = provider != "openrouter";
                let catalog = ui.accounts.get(&source);
                let models: &[String] = if separate_catalog {
                    catalog.and_then(|c| c.as_deref().ok()).unwrap_or_default()
                } else if is_server && !info.allowed_models.is_empty() {
                    &info.allowed_models
                } else {
                    &ui.catalog
                };
                let expanded = ui.expanded.as_ref() == Some(&source)
                    || (ui.expanded.is_none()
                        && is_server
                        && !info.allowed_models.is_empty()
                        && active.is_none());
                let key = source.clone();
                list = list.child(
                    div()
                        .id(format!("router-{key}"))
                        .button(label.clone())
                        .aria_expanded(expanded)
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .h(px(33.))
                        .px(px(9.))
                        .rounded(theme::radius_md())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::hover_strong()))
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::text_secondary())
                        .child(icons::icon(
                            if is_server {
                                IconName::Server
                            } else {
                                IconName::Lock
                            },
                            16.,
                            theme::text_secondary(),
                        ))
                        .child(div().min_w(px(0.)).flex_1().truncate().child(label))
                        .when(!separate_catalog || catalog.is_some(), |el| {
                            el.child(models.len().to_string())
                        })
                        .child(icons::chevron(
                            IconName::ChevronRight,
                            expanded,
                            14.,
                            theme::text_secondary(),
                        ))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            if !expanded && separate_catalog {
                                app.load_key_catalog(&key, cx);
                            }
                            app.provider_settings.router.expanded =
                                Some(if expanded { String::new() } else { key.clone() });
                            app.provider_settings
                                .router
                                .search
                                .update(cx, |f, cx| f.clear(cx));
                            cx.notify();
                        })),
                );
                if !expanded {
                    continue;
                }
                let manual = separate_catalog
                    && !matches!(
                        provider,
                        "commandcode" | "opencode" | "opencode-go" | "cline-pass" | "kilo-free"
                    );
                if manual || models.len() > 7 {
                    list = list.child(super::router::search_box(&ui.search));
                    if manual && query.is_empty() && !models.is_empty() {
                        list = list.child(message("You can also enter an exact model ID."));
                    }
                }
                let mut count = 0;
                let current = match selection {
                    Some(ChatRoute::Server { model }) if is_server => Some(model),
                    Some(ChatRoute::Personal { key_id, model }) if key_id == &source => Some(model),
                    _ => None,
                };
                let typed = query.trim().to_owned();
                let custom = manual
                    && !typed.is_empty()
                    && typed.len() <= 200
                    && typed
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"/-_:~.".contains(&c))
                    && !models.contains(&typed);
                let ordered = current
                    .filter(|m| models.contains(m) || (manual && **m != typed))
                    .into_iter()
                    .chain(models.iter().filter(|m| Some(*m) != current))
                    .chain(custom.then_some(&typed));
                for model in ordered.filter(|m| super::router::matches_query(m, &query)) {
                    count += 1;
                    let route = if is_server {
                        ChatRoute::Server {
                            model: model.clone(),
                        }
                    } else {
                        ChatRoute::Personal {
                            key_id: source.clone(),
                            model: model.clone(),
                        }
                    };
                    let chosen = selection == Some(&route);
                    list = list.child(
                        div()
                            .id(format!("router-{source}-{model}"))
                            .flex_shrink_0()
                            .h(px(33.))
                            .px(px(9.))
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .rounded(theme::radius_md())
                            .cursor_pointer()
                            .choice(Role::MenuItemRadio, model.clone(), chosen)
                            .when(chosen, |el| el.bg(theme::elevated()))
                            .hover(|s| s.bg(theme::hover_strong()))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .truncate()
                                    .text_size(px(13.5))
                                    .text_color(theme::text_primary())
                                    .child(if custom && model == &typed {
                                        format!("Use ID · {typed}")
                                    } else {
                                        model.clone()
                                    }),
                            )
                            .when(chosen, |el| {
                                el.child(icons::icon(IconName::Check, 17., theme::text_primary()))
                            })
                            // Commit the pressed row before focus or catalog updates can
                            // move it out from under the pointer between down and up.
                            .on_mouse_down(gpui::MouseButton::Left, {
                                let route = route.clone();
                                cx.listener(move |app, _, window, cx| {
                                    window.prevent_default();
                                    cx.stop_propagation();
                                    app.pick_route(&route, window, cx);
                                })
                            })
                            .on_click(cx.listener(move |app, event, window, cx| {
                                if !matches!(event, gpui::ClickEvent::Mouse(_)) {
                                    app.pick_route(&route, window, cx);
                                }
                            })),
                    );
                }
                if count == 0 && (separate_catalog || ui.error.is_none()) {
                    if separate_catalog && models.is_empty() && catalog.is_some() {
                        list = list.child(crate::widgets::error_notice(if manual {
                            "No catalog. Check the key or enter a model ID."
                        } else {
                            "Catalog unavailable. Reopen to retry."
                        }));
                    } else {
                        list = list.child(message(if models.is_empty() {
                            "Loading models…"
                        } else {
                            "No matching models"
                        }));
                    }
                }
            }
        }
        if self.needs_provider() && ui.info.is_some() && !available {
            list = list.child(message(if private {
                "Add a provider in Provider settings or choose a desktop model below."
            } else {
                "Choose a desktop model for this shared chat."
            }));
        }
        if let Some(error) = ui.error {
            list = list.child(crate::widgets::error_notice(error));
        }
        if let Some(ChatRoute::Personal { key_id, .. }) = selection
            && ui
                .info
                .as_ref()
                .is_some_and(|i| !i.keys.iter().any(|k| &k.id == key_id))
        {
            list = list.child(crate::widgets::error_notice("Connection removed. Choose another model."));
        }
        if let Some(ChatRoute::Server { model }) = selection
            && self.server_available() && !ui.allowed(model)
        {
            list = list.child(crate::widgets::error_notice("Model no longer allowed. Choose a server model."));
        }
        let mut loading = false;
        if self.selected_bot().is_some() {
            let picker = &self.provider_settings.picker;
            let mut providers = Provider::ALL;
            providers.sort_by_key(|p| !active.is_some_and(|s| s.provider == *p));
            for provider in providers {
                let current = active
                    .filter(|s| s.provider == provider)
                    .map(|s| s.model.as_str());
                let catalog = picker.catalogs.get(&provider);
                match catalog {
                    Some(Catalog::Loading) | None => {
                        loading = true;
                        continue;
                    }
                    Some(Catalog::Missing) if current.is_none() => continue,
                    _ => {}
                }
                available = true;
                let header = div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .h(px(33.))
                    .px(px(9.))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::text_secondary())
                    .child(icons::icon(
                        mark(Some(provider)),
                        16.,
                        theme::text_secondary(),
                    ))
                    .child(provider.label());
                let Some(Catalog::Ready(models, _)) = catalog else {
                    let signing_in = matches!(
                        self.provider_settings.status.get(&provider),
                        Some(Status::SigningIn)
                    );
                    let action = match catalog {
                        Some(Catalog::SignedOut) if signing_in => "Signing in…",
                        Some(Catalog::SignedOut) => "Sign in",
                        Some(Catalog::Missing) => "Install guide",
                        _ => "Retry",
                    };
                    list = list.child(
                        header.child(div().flex_1()).child(
                            div()
                                .id(format!("picker-fix-{provider:?}"))
                                .rounded(px(7.))
                                .px(px(8.))
                                .h(px(26.))
                                .flex()
                                .items_center()
                                .text_color(theme::text_primary())
                                .bg(theme::elevated())
                                .when(!signing_in, |el| {
                                    el.button(action).cursor_pointer()
                                        .hover(|s| s.bg(theme::hover_strong()))
                                        .on_click(cx.listener(move |app, _, _, cx| {
                                            app.provider_action(provider, cx)
                                        }))
                                })
                                .child(action),
                        ),
                    );
                    if let Some(Catalog::Failed(reason)) = catalog {
                        list = list.child(crate::widgets::error_notice(reason.to_owned()));
                    }
                    continue;
                };
                let collapsed = picker.collapsed.contains(&provider);
                list = list.child(
                    header
                        .id(format!("picker-header-{provider:?}"))
                        .button(provider.label())
                        .aria_expanded(!collapsed)
                        .rounded(theme::radius_md())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::hover_strong()))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.))
                                .text_color(theme::text_muted())
                                .child(models.len().to_string()),
                        )
                        .child(icons::chevron(
                            IconName::ChevronRight,
                            !collapsed,
                            14.,
                            theme::text_secondary(),
                        ))
                        .on_click(cx.listener(move |app, _, _, cx| {
                            let set = &mut app.provider_settings.picker.collapsed;
                            if !set.remove(&provider) {
                                set.insert(provider);
                            }
                            cx.notify();
                        })),
                );
                if collapsed {
                    continue;
                }
                let mut rows = div().flex_shrink_0().flex().flex_col().gap(px(2.));
                let selected = match current {
                    Some("") => models.iter().find(|m| m.default).map(|m| m.id.as_str()),
                    id => id,
                };
                if current.is_some() && !models.iter().any(|m| m.matches(selected)) {
                    let saved = current.unwrap_or_default();
                    rows = rows.child(self.model_row(
                        Some(provider),
                        saved.to_owned(),
                        if saved.is_empty() {
                            "Provider default".to_owned()
                        } else {
                            format!("{saved} · Custom")
                        },
                        true,
                        None,
                        cx,
                    ));
                }
                // Put the current choice in view even with a long catalog.
                let mut ordered: Vec<_> = models.iter().collect();
                ordered.sort_by_key(|m| !m.matches(selected));
                for model in ordered {
                    let chosen = model.matches(selected);
                    let saved = active.filter(|_| chosen).and_then(|s| s.effort.as_deref());
                    let choice = model.choice(selected, saved);
                    let level = choice.map(|e| e.level.clone());
                    let id = choice
                        .map(|e| e.id.clone())
                        .unwrap_or_else(|| model.id.clone());
                    let key = (provider, model.id.clone());
                    let expanded = picker.expanded.as_ref() == Some(&key);
                    let button = choice.filter(|_| model.efforts.len() > 1).map(|effort| {
                        div()
                            .id(format!("effort-{provider:?}-{}", model.id))
                            .relative()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .px(px(7.))
                            .h(px(24.))
                            .rounded(px(7.))
                            .bg(theme::nested_control(expanded))
                            .text_size(px(12.))
                            .text_color(theme::text_primary())
                            .cursor_pointer()
                            .button(format!("Effort: {}", effort.label()))
                .aria_expanded(expanded)
                            .hover(|s| s.bg(theme::nested_control_hover()))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                cx.stop_propagation();
                                let picker = &mut app.provider_settings.picker;
                                picker.expanded = (!expanded).then(|| key.clone());
                                cx.notify();
                            }))
                            .child(effort.label())
                            .child(icons::chevron(
                                IconName::ChevronDown,
                                expanded,
                                13.,
                                theme::text_primary(),
                            ))
                    });
                    let effort_popup =
                        if expanded {
                            let options = model.efforts.iter().map(|effort| {
                                let id = effort.id.clone();
                                let level = effort.level.clone();
                                let checked = choice == Some(effort);
                                div()
                                    .id(format!("effort-option-{level}"))
                                    .flex_shrink_0()
                                    .h(px(26.))
                                    .px(px(9.))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .rounded(px(6.))
                                    .cursor_pointer()
                                    .choice(Role::MenuItemRadio, effort.label(), checked)
                                    .hover(|s| s.bg(theme::hover_strong()))
                                    .text_size(px(12.5))
                                    .text_color(theme::text_primary())
                                    .on_click(cx.listener(move |app, _, w, cx| {
                                        app.pick_model(
                                            Some(provider),
                                            id.clone(),
                                            Some(level.clone()),
                                            w,
                                            cx,
                                        )
                                    }))
                                    .child(effort.label())
                                    .when(checked, |el| {
                                        el.child(icons::icon(
                                            IconName::Check,
                                            15.,
                                            theme::text_primary(),
                                        ))
                                    })
                            });
                            let popup = div()
                                .id("effort-options")
                                .occlude()
                                .w(px(144.))
                                .flex()
                                .flex_col()
                                .p(px(4.))
                                .rounded(px(10.))
                                .bg(theme::surface_recessed())
                                .border_1()
                                .border_color(theme::composer_border())
                                .shadow_lg()
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .on_scroll(|_, _, cx| cx.stop_propagation())
                                .children(options);
                            Some(crate::widgets::trigger_popup("effort-open", 24., 4., popup))
                        } else {
                            None
                        };
                    rows = rows.child(
                        self.model_row(Some(provider), id, model.name.clone(), chosen, level, cx)
                            .children(button.map(|el| el.children(effort_popup))),
                    );
                }
                list = list.child(crate::motion::reveal(format!("models-{provider:?}"), rows));
            }
        }
        if loading {
            list = list.child(message("Loading models…"));
        } else if !available {
            list = list.child(message(if self.selected_bot().is_some() {
                "Sign in under Provider settings to see models."
            } else {
                "Select a bot to choose a model."
            }));
        }
        let menu = div()
            .id("chat-model-picker")
            .absolute()
            .bottom(gpui::relative(1.))
            .right_0()
            .mb(px(6.))
            .occlude()
            .shadow_lg()
            .w(px(316.))
            .p(px(6.))
            .rounded(px(16.))
            .bg(theme::popover_bg())
            .border_1()
            .border_color(theme::composer_border())
            .flex()
            .flex_col()
            .on_click(cx.listener(|app, _, _, cx| {
                cx.stop_propagation();
                if app.provider_settings.picker.expanded.take().is_some() {
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(|app, _, _, cx| {
                if app.provider_settings.picker.expanded.take().is_some() {
                    cx.notify();
                }
            }))
            .child(list)
            .child(
                div()
                    .h(px(1.))
                    .mx(px(6.))
                    .my(px(5.))
                    .bg(theme::border_subtle()),
            )
            .when(self.server_available(), |el| el.child(self.model_row(
                None,
                String::new(),
                "Boots server · Default".into(),
                active.is_none() && selection.is_none(),
                None,
                cx,
            )))
            .child(provider_action(
                "manage-models",
                IconName::Settings,
                "Provider settings",
                cx.listener(|app, _, w, cx| app.open_settings(SettingsTab::Models, w, cx)),
            ));
        frame.surface(menu)
    }

    fn model_row(
        &self,
        provider: Option<Provider>,
        id: String,
        name: String,
        selected: bool,
        effort: Option<String>,
        cx: &Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(format!("chat-model-{provider:?}-{id}"))
            .flex_shrink_0()
            .w_full()
            .h(px(33.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded(theme::radius_md())
            .cursor_pointer()
            .choice(Role::MenuItemRadio, name.clone(), selected)
            .when(selected, |el| el.bg(theme::elevated()))
            .focus_visible(|s| s.bg(theme::hover_strong()))
            .hover(|s| s.bg(theme::hover_strong()))
            .on_click(cx.listener(move |app, _, w, cx| {
                app.pick_model(provider, id.clone(), effort.clone(), w, cx)
            }))
            .when(provider.is_none(), |el| {
                el.child(icons::icon(IconName::Server, 16., theme::text_secondary()))
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(px(13.5))
                    .text_color(theme::text_primary())
                    .child(name),
            )
            .when(selected, |el| {
                el.child(icons::icon(IconName::Check, 17., theme::text_primary()))
            })
    }
}

fn message(label: impl Into<gpui::SharedString>) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .p(px(9.))
        .text_size(px(13.))
        .text_color(theme::text_secondary())
        .child(label.into())
}
