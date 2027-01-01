//! The Vault dialog: passwords, keys and what the computer of a bot may use.

use crate::a11y::Control;
use crate::{
    app::{BootsApp, ChatLine, Overlay, Role},
    icons::{IconName, icon},
    line_input::LineInput,
    motion::Frame,
    runtime, theme,
    widgets::{compact_button, danger_button, modal_close},
};
use boots_client::vault::{self, Auth, Item, List, Save};
use gpui::{AnyElement, Context, Entity, Focusable, FontWeight, Window, div, prelude::*, px};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Passwords,
    Keys,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    Off,
    Https,
    Postgres,
}

impl Access {
    fn for_item(item: &Item) -> Self {
        if !item.endpoint.is_empty() {
            Self::Https
        } else if item.computer {
            Self::Postgres
        } else {
            Self::Off
        }
    }
}

struct Form {
    auth: Auth,
    name: Entity<LineInput>,
    label: Entity<LineInput>,
    hint: Entity<LineInput>,
    username: Entity<LineInput>,
    endpoint: Entity<LineInput>,
    secret: Entity<LineInput>,
    visible: bool,
    access: Access,
    computer: bool,
    expanded: bool,
}

pub(crate) struct VaultUi {
    pub(crate) bot: String,
    search: Entity<LineInput>,
    filter: Filter,
    adding: bool,
    list: Option<List>,
    selected: Option<usize>,
    form: Option<Form>,
    request_session: Option<(String, Option<i64>)>,
    confirm: bool,
    busy: bool,
    error: Option<String>,
}

fn suggested_name(title: &str, auth: Auth) -> String {
    let name = title
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_")
        .to_ascii_uppercase();
    let name = &name[..name.len().min(64)];
    if vault::valid_name(name) {
        name.into()
    } else if auth == Auth::Basic {
        "PASSWORD".into()
    } else {
        "API_KEY".into()
    }
}

impl Form {
    fn new(
        auth: Auth,
        item: Option<&Item>,
        title: Option<String>,
        cx: &mut Context<BootsApp>,
    ) -> Self {
        let suggested = title
            .as_ref()
            .map(|t| suggested_name(t, auth))
            .unwrap_or_default();
        let name = cx.new(|cx| {
            LineInput::new(
                item.map_or(suggested, |i| i.name.clone()),
                "SERVICE_TOKEN",
                cx,
            )
        });
        let secret = cx.new(|cx| {
            LineInput::password(
                if item.is_some() {
                    "••••••••••••"
                } else {
                    ""
                },
                cx,
            )
        });
        let endpoint = cx.new(|cx| {
            LineInput::new(
                item.map(|i| i.endpoint.clone()).unwrap_or_default(),
                "https://api.example.com/account",
                cx,
            )
        });
        let username = cx.new(|cx| {
            LineInput::new(
                item.map(|i| i.username.clone()).unwrap_or_default(),
                "Username or email",
                cx,
            )
        });
        for input in [&name, &secret, &endpoint, &username] {
            cx.observe(input, |_, _, cx| cx.notify()).detach();
        }
        Self {
            auth,
            name,
            username,
            endpoint,
            secret,
            visible: false,
            access: item.map_or(Access::Off, Access::for_item),
            computer: item.is_some_and(|i| i.computer && !i.endpoint.is_empty()),
            expanded: title.is_none(),
            label: cx.new(|cx| {
                LineInput::new(
                    item.map(|i| i.label.clone()).or(title).unwrap_or_default(),
                    "Optional display name",
                    cx,
                )
            }),
            hint: cx.new(|cx| {
                LineInput::new(
                    item.map(|i| i.hint.clone()).unwrap_or_default(),
                    "When should the bot use this?",
                    cx,
                )
            }),
        }
    }

    fn item(&self, cx: &Context<BootsApp>) -> Item {
        Item {
            name: self.name.read(cx).text().trim().into(),
            auth: self.auth,
            label: self.label.read(cx).text(),
            hint: self.hint.read(cx).text(),
            username: self.username.read(cx).text(),
            computer: self.access == Access::Postgres
                || (self.access == Access::Https && self.computer),
            endpoint: if self.access == Access::Https {
                self.endpoint.read(cx).text().trim().into()
            } else {
                String::new()
            },
        }
    }
}

impl VaultUi {
    fn selected(&self) -> Option<&Item> {
        self.list.as_ref()?.items.get(self.selected?)
    }
    fn can_save(&self, cx: &Context<BootsApp>) -> bool {
        let Some(form) = &self.form else { return false };
        let item = form.item(cx);
        !self.busy
            && self.list.is_some()
            && vault::valid_name(&item.name)
            && (self.selected.is_some() || !form.secret.read(cx).content.is_empty())
            && (form.access != Access::Https
                || (!item.endpoint.is_empty()
                    && (form.auth != Auth::Basic || !item.username.trim().is_empty())))
    }
}

enum Action {
    Load,
    Save(Save),
    Remove(String, i64),
}

impl BootsApp {
    pub(crate) fn hide_vault_secret(&mut self, cx: &mut Context<Self>) {
        if let Some(f) = self
            .vault
            .as_mut()
            .and_then(|v| v.form.as_mut())
            .filter(|f| f.visible)
        {
            f.visible = false;
            f.secret.update(cx, |input, cx| input.set_masked(true, cx));
        }
    }

    pub(crate) fn vault_card(
        &self,
        idx: usize,
        line: &ChatLine,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        if line.role != Role::Assistant {
            return None;
        }
        let call = line.tool_calls.iter().find(|c| {
            c.done
                && c.ok
                && c.connector == "Vault"
                && matches!(c.tool.as_str(), vault::PASSWORD | vault::KEY)
        })?;
        let bot = self.selected_bot()?;
        let title = call.summary.clone();
        let auth = if call.tool == vault::PASSWORD {
            Auth::Basic
        } else {
            Auth::Bearer
        };
        let active = bot.owned && !bot.shared && !self.streaming && idx + 1 == self.messages.len();
        let bot_id = bot.id.clone();
        Some(
            div()
                .text_color(theme::text_primary())
                .mt(px(8.))
                .mb(px(6.))
                .w_full()
                .max_w(px(448.))
                .rounded(px(20.))
                .bg(theme::surface_card())
                .border_1()
                .border_color(theme::border_card())
                .p(px(14.))
                .flex()
                .items_center()
                .gap(px(12.))
                .child(symbol(auth))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(div().text_size(px(15.)).truncate().child(title.clone()))
                        .child(caption(if active {
                            "Vault · Opens a secure form"
                        } else {
                            "Vault · Credential request"
                        })),
                )
                .when(active, |el| {
                    el.child(compact_button(
                        format!("vault-request-{idx}"),
                        "Open",
                        None,
                        true,
                        cx.listener(move |app, _, w, cx| {
                            app.open_vault(bot_id.clone(), Some((auth, title.clone())), w, cx)
                        }),
                    ))
                })
                .into_any_element(),
        )
    }

    pub(crate) fn open_vault(
        &mut self,
        bot: String,
        request: Option<(Auth, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self
            .bots
            .iter()
            .any(|b| b.id == bot && b.owned && !b.shared)
        {
            return;
        }
        self.prepare_modal();
        let search = cx.new(|cx| LineInput::new("", "Search by name, label or hint", cx));
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        let form = request.map(|(auth, title)| Form::new(auth, None, Some(title), cx));
        let request_session = form
            .as_ref()
            .and_then(|_| Some((self.session_id.clone()?, self.messages.last()?.seq)));
        if let Some(form) = &form {
            window.focus(&form.secret.read(cx).focus_handle(cx), cx);
        } else {
            window.focus(&self.settings_focus, cx);
        }
        self.overlay = Overlay::Vault;
        self.vault = Some(VaultUi {
            bot,
            search,
            list: None,
            selected: None,
            form,
            request_session,
            filter: Filter::All,
            adding: false,
            busy: false,
            error: None,
            confirm: false,
        });
        self.vault_action(Action::Load, cx);
    }

    pub(crate) fn vault_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(v) = &mut self.vault else {
            return;
        };
        if v.busy && v.list.is_some() {
            return;
        }
        v.error = None;
        window.focus(&self.settings_focus, cx);
        if v.confirm {
            v.confirm = false;
        } else if v.adding {
            v.adding = false;
        } else if v.request_session.is_some() || (v.form.is_none() && v.selected.is_none()) {
            self.vault = None;
            self.overlay = Overlay::None;
            window.focus(&self.composer_field.read(cx).focus_handle(cx), cx);
        } else if v.form.take().is_none() {
            v.selected = None;
        }
        cx.notify();
    }

    fn vault_edit(
        &mut self,
        auth: Auth,
        postgres: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(v) = &mut self.vault else {
            return;
        };
        v.adding = false;
        v.confirm = false;
        let mut form = Form::new(auth, v.selected(), None, cx);
        if postgres {
            form.access = Access::Postgres;
            form.name
                .update(cx, |field, cx| field.set_content("DATABASE_URL", cx));
            window.focus(&form.secret.read(cx).focus_handle(cx), cx);
        } else {
            window.focus(&form.name.read(cx).focus_handle(cx), cx);
        }
        v.form = Some(form);
        cx.notify();
    }

    fn save_vault(&mut self, cx: &mut Context<Self>) {
        let Some(v) = self.vault.as_ref().filter(|v| v.can_save(cx)) else {
            return;
        };
        let form = v.form.as_ref().unwrap();
        let save = Save {
            revision: v.list.as_ref().unwrap().revision,
            original: v.selected().map(|i| i.name.clone()),
            item: form.item(cx),
            value: form.secret.read(cx).text(),
        };
        self.hide_vault_secret(cx);
        self.vault_action(Action::Save(save), cx);
    }

    fn vault_action(&mut self, action: Action, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        let Some(v) = self.vault.as_mut().filter(|v| !v.busy) else {
            return;
        };
        let bot = v.bot.clone();
        let generation = v.search.entity_id();
        let loading = matches!(action, Action::Load);
        let resume = matches!(&action, Action::Save(save) if save.item.computer || !save.item.endpoint.is_empty());
        v.busy = true;
        v.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move {
                match action {
                    Action::Load => client.list_vault(&bot).await,
                    Action::Save(save) => client.save_vault(&bot, &save).await,
                    Action::Remove(name, revision) => {
                        client.remove_vault(&bot, &name, revision).await
                    }
                }
            })
            .await;
            let _ = this.update(cx, |app, cx| {
                let Some(v) = app
                    .vault
                    .as_mut()
                    .filter(|v| v.search.entity_id() == generation)
                else {
                    return;
                };
                v.busy = false;
                cx.notify();
                match result {
                    Err(e) => {
                        v.error = Some(e.to_string());
                        if let Some(f) = &mut v.form {
                            f.expanded = true;
                        }
                    }
                    Ok(list) => {
                        v.list = Some(list);
                        if !loading {
                            app.vault_saved(resume, cx);
                        }
                    }
                }
            });
        })
        .detach();
    }

    fn vault_saved(&mut self, resume: bool, cx: &mut Context<Self>) {
        let Some(v) = &mut self.vault else { return };
        let Some((session, seq)) = v.request_session.take() else {
            v.form = None;
            v.selected = None;
            v.confirm = false;
            v.filter = Filter::All;
            v.search.update(cx, |s, cx| s.clear(cx));
            return;
        };
        let same_request = self.session_id.as_ref() == Some(&session)
            && self.selected_bot_id.as_ref() == Some(&v.bot)
            && self.messages.last().is_some_and(|line| line.seq == seq);
        self.vault = None;
        self.overlay = Overlay::None;
        // Never send a user's draft, quote or attachments with the acknowledgement.
        if resume
            && same_request
            && !self.streaming
            && self.reply_preview.is_none()
            && self.attachments.is_empty()
            && self.composer_field.read(cx).content.is_empty()
        {
            self.composer_field.update(cx, |field, cx| {
                field.set_content(
                    "The requested credential is ready in Vault. Continue the task.",
                    cx,
                )
            });
            self.send_message(cx);
        } else {
            self.show_toast(
                if resume {
                    "Saved in Vault"
                } else {
                    "Saved in Vault · Bot access is off"
                },
                cx,
            );
        }
    }
}

fn caption(text: impl Into<gpui::SharedString>) -> gpui::Div {
    div()
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(theme::text_secondary())
        .child(text.into())
}

fn symbol(auth: Auth) -> impl IntoElement {
    div()
        .size(px(32.))
        .flex_shrink_0()
        .rounded(px(9.))
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(theme::border_subtle())
        .child(icon(
            if auth == Auth::Basic {
                IconName::Key
            } else {
                IconName::Terminal2
            },
            18.,
            theme::text_secondary(),
        ))
}

fn primary(
    id: &'static str,
    text: &'static str,
    enabled: bool,
    click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .readable(gpui::Role::Button, text)
        .rounded_full()
        .px(px(15.))
        .h(px(34.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .bg(if enabled {
            theme::text_primary()
        } else {
            theme::border_focus()
        })
        .text_color(theme::chat_bg())
        .child(text)
        .when(enabled, |el| {
            el.button(text).cursor_pointer()
                .hover(|s| s.bg(theme::control_icon()))
                .on_click(click)
        })
}

fn field(label: &'static str, input: &Entity<LineInput>) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(caption(label))
        .child(input.clone())
}

fn auth_name(auth: Auth) -> &'static str {
    match auth {
        Auth::Basic => "Password",
        Auth::Bearer => "Bearer token",
        Auth::ApiKey => "X-API-Key",
    }
}

impl BootsApp {
    pub(crate) fn render_vault(
        &self,
        frame: Frame,
        available: gpui::Pixels,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let v = self.vault.as_ref()?;
        let bot = self.bots.iter().find(|b| b.id == v.bot)?;
        let listing = v.selected.is_none() && v.form.is_none();
        let title = if let Some(item) = v.selected() {
            if v.form.is_some() {
                format!("Edit {}", item.name)
            } else {
                item.name.clone()
            }
        } else if let Some(f) = &v.form {
            if v.request_session.is_some() {
                f.label.read(cx).text()
            } else if f.access == Access::Postgres {
                "Add PostgreSQL connection".into()
            } else if f.auth == Auth::Basic {
                "Add password".into()
            } else {
                "Add API key".into()
            }
        } else {
            "Vault".into()
        };
        let mut content = div()
            .id("vault-content")
            .track_focus(&self.settings_focus)
            .w_full()
            .max_w(px(if listing { 680. } else { 460. }))
            .max_h(if listing {
                available.min(px(640.))
            } else {
                available
            })
            .flex()
            .flex_col()
            .rounded(px(24.))
            .overflow_hidden()
            .shadow_xl()
            .bg(if listing {
                theme::modal_bg()
            } else {
                theme::surface_card()
            })
            .text_color(theme::text_primary())
            .text_size(px(14.))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .px(px(24.))
                    .pt(px(20.))
                    .pb(px(16.))
                    .flex_shrink_0()
                    .flex()
                    .gap(px(10.))
                    .items_center()
                    .when_some(v.selected(), |el, item| el.child(symbol(item.auth)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(if listing { 22. } else { 18. }))
                            .font_weight(FontWeight::MEDIUM)
                            .child(title),
                    )
                    .when(listing, |el| {
                        el.child(caption(bot.name.clone()).max_w(px(210.)).truncate())
                    })
                    .child(modal_close(
                        "vault-close",
                        cx.listener(|app, _, w, cx| app.vault_back(w, cx)),
                    )),
            );
        if let Some(error) = &v.error {
            content = content.child(
                div()
                    .px(px(24.))
                    .pb(px(12.))
                    .text_color(theme::danger_text())
                    .child(error.clone()),
            );
        }
        let scroll = div()
            .id(if listing {
                "vault-list-scroll"
            } else {
                "vault-item-scroll"
            })
            .min_h_0()
            .overflow_y_scroll()
            .px(px(24.))
            .pb(px(22.));
        if let Some(f) = &v.form {
            content = content.child(scroll.child(self.vault_fields(v, f, cx)).when(
                v.list.is_none() && !v.busy,
                |el| {
                    el.child(compact_button(
                        "vault-retry",
                        "Try again",
                        None,
                        true,
                        cx.listener(|app, _, _, cx| app.vault_action(Action::Load, cx)),
                    ))
                },
            ));
        } else if let Some(item) = v.selected() {
            let detail = self.vault_detail(v, item, v.list.as_ref()?.revision, cx);
            content = content.child(scroll.child(detail));
        } else if let Some(list) = &v.list {
            let (controls, card) = self.vault_list(v, list, cx);
            content = content.child(controls).child(scroll.child(card)).child(
                caption("Encrypted on your server with ML-KEM-768 and AES-256-GCM")
                    .px(px(24.))
                    .pb(px(18.))
                    .flex_shrink_0(),
            );
        } else {
            content = content.child(scroll.child(compact_button(
                "vault-refresh",
                if v.busy { "Loading…" } else { "Try again" },
                None,
                !v.busy,
                cx.listener(|app, _, _, cx| app.vault_action(Action::Load, cx)),
            )));
        }
        Some(
            frame
                .surface(
                    div()
                        .id("vault-backdrop")
                        .absolute()
                        .inset_0()
                        .occlude()
                        .bg(theme::modal_backdrop())
                        .flex()
                        .items_center()
                        .justify_center()
                        .p(px(18.))
                        .on_scroll(|_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|app, _, w, cx| {
                            cx.stop_propagation();
                            app.vault_back(w, cx);
                        }))
                        .child(frame.panel(content)),
                )
                .into_any_element(),
        )
    }

    fn vault_detail(&self, v: &VaultUi, item: &Item, rev: i64, cx: &Context<Self>) -> gpui::Div {
        let mut rows = vec![
            ("Variable", item.name.as_str()),
            (
                "Type",
                if Access::for_item(item) == Access::Postgres {
                    "PostgreSQL"
                } else {
                    auth_name(item.auth)
                },
            ),
            ("Value", "••••••••••••"),
        ];
        for (name, value) in [
            ("Label", &item.label),
            ("Username", &item.username),
            ("Hint", &item.hint),
            ("HTTPS GET", &item.endpoint),
        ] {
            if !value.is_empty() {
                rows.push((name, value));
            }
        }
        if item.computer {
            rows.push(("Computer", "Protected variable"));
        } else if item.endpoint.is_empty() {
            rows.push(("Bot access", "Off"));
        }
        let auth = item.auth;
        let name = item.name.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(
                div()
                    .rounded(px(14.))
                    .border_1()
                    .border_color(theme::border_subtle())
                    .children(rows.into_iter().enumerate().map(|(i, (key, val))| {
                        div()
                            .px(px(14.))
                            .py(px(12.))
                            .flex()
                            .gap(px(10.))
                            .items_center()
                            .when(i > 0, |el| {
                                el.border_t_1().border_color(theme::border_subtle())
                            })
                            .child(caption(key).w(px(90.)).flex_shrink_0())
                            .child(div().min_w_0().flex_1().child(val.to_owned()))
                    })),
            )
            .when(v.confirm, |el| {
                el.child(caption(
                    "Remove this credential permanently? The bot will lose access.",
                ))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(danger_button(
                        "vault-remove",
                        if v.confirm {
                            "Confirm removal"
                        } else {
                            "Remove"
                        },
                        cx.listener(move |app, _, _, cx| {
                            if let Some(ui) = &mut app.vault {
                                if ui.confirm {
                                    app.vault_action(Action::Remove(name.clone(), rev), cx);
                                } else {
                                    ui.confirm = true;
                                    cx.notify();
                                }
                            }
                        }),
                    ))
                    .child(div().flex_1())
                    .when(!v.confirm, |el| {
                        el.child(compact_button(
                            "vault-edit",
                            "Edit",
                            None,
                            !v.busy,
                            cx.listener(move |app, _, w, cx| app.vault_edit(auth, false, w, cx)),
                        ))
                    })
                    .child(primary(
                        "vault-done",
                        if v.confirm { "Cancel" } else { "Done" },
                        !v.busy,
                        cx.listener(|app, _, w, cx| app.vault_back(w, cx)),
                    )),
            )
    }

    fn vault_list(&self, v: &VaultUi, list: &List, cx: &Context<Self>) -> (gpui::Div, gpui::Div) {
        let query = v.search.read(cx).text().trim().to_lowercase();
        let matches = |i: &Item, filter: Filter| match filter {
            Filter::All => true,
            Filter::Passwords => i.auth == Auth::Basic,
            Filter::Keys => i.auth != Auth::Basic,
        };
        let rows: Vec<_> = list
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| {
                matches(i, v.filter)
                    && [&i.name, &i.label, &i.hint]
                        .iter()
                        .any(|text| text.to_lowercase().contains(&query))
            })
            .collect();
        let controls = div()
            .px(px(24.))
            .pb(px(14.))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().child(v.search.clone()))
                    .child(primary(
                        "vault-add",
                        if v.adding { "Cancel" } else { "Add item" },
                        true,
                        cx.listener(|app, _, _, cx| {
                            if let Some(v) = &mut app.vault {
                                v.adding = !v.adding;
                                cx.notify();
                            }
                        }),
                    )),
            )
            .when(v.adding, |el| {
                el.child(
                    div().flex().justify_end().gap(px(8.)).children(
                        [
                            (Auth::Basic, "Password", false),
                            (Auth::Bearer, "API key", false),
                            (Auth::Basic, "PostgreSQL", true),
                        ]
                        .into_iter()
                        .map(|(auth, label, postgres)| {
                            compact_button(
                                format!("vault-add-{label}"),
                                label,
                                None,
                                true,
                                cx.listener(move |app, _, w, cx| {
                                    app.vault_edit(auth, postgres, w, cx)
                                }),
                            )
                        }),
                    ),
                )
            })
            .child(
                div().flex().items_center().gap(px(5.)).children(
                    [
                        (Filter::All, "All"),
                        (Filter::Passwords, "Passwords"),
                        (Filter::Keys, "API keys"),
                    ]
                    .into_iter()
                    .map(|(filter, text)| {
                        let count = list.items.iter().filter(|i| matches(i, filter)).count();
                        div()
                            .id(text)
                            .choice(gpui::Role::Tab, text, v.filter == filter)
                            .px(px(10.))
                            .py(px(5.))
                            .rounded_full()
                            .cursor_pointer()
                            .text_size(px(13.))
                            .text_color(if v.filter == filter {
                                theme::text_primary()
                            } else {
                                theme::text_secondary()
                            })
                            .when(v.filter == filter, |el| el.bg(theme::surface_card_hover()))
                            .hover(|s| s.bg(theme::elevated()))
                            .child(format!("{text}  {count}"))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                if let Some(v) = &mut app.vault {
                                    v.filter = filter;
                                    cx.notify();
                                }
                            }))
                    }),
                ),
            );
        let card = div()
            .bg(theme::surface_card())
            .rounded(px(20.))
            .p(px(8.))
            .flex()
            .flex_col()
            .when(rows.is_empty(), |el| {
                el.child(
                    div()
                        .py(px(28.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(10.))
                        .child(icon(IconName::Lock, 25., theme::text_secondary()))
                        .child(if list.items.is_empty() {
                            "Add a password or API key"
                        } else {
                            "No matching items"
                        })
                        .when(list.items.is_empty(), |el| {
                            el.child(caption("Only you can enable bot access for each item."))
                        }),
                )
            })
            .children(rows.into_iter().map(|(idx, item)| {
                let label = if item.label.is_empty() {
                    &item.name
                } else {
                    &item.label
                };
                div()
                    .id(("vault-item", idx))
                    .button(label.clone())
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .px(px(10.))
                    .py(px(9.))
                    .cursor_pointer()
                    .rounded(px(12.))
                    .hover(|s| s.bg(theme::surface_card_hover()))
                    .child(symbol(item.auth))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().truncate().child(label.clone()))
                            .when(!item.label.is_empty() && item.label != item.name, |el| {
                                el.child(caption(item.name.clone()).truncate())
                            }),
                    )
                    .when(item.computer || !item.endpoint.is_empty(), |el| {
                        el.child(caption(match Access::for_item(item) {
                            Access::Postgres => "PostgreSQL",
                            _ if item.computer => "Computer",
                            _ => "Bot access",
                        }))
                    })
                    .child(icon(IconName::ChevronRight, 16., theme::text_muted()))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        if let Some(v) = &mut app.vault {
                            v.adding = false;
                            v.selected = Some(idx);
                            cx.notify();
                        }
                    }))
            }));
        (controls, card)
    }

    fn vault_fields(&self, v: &VaultUi, f: &Form, cx: &Context<Self>) -> impl IntoElement + use<> {
        let request = v.request_session.is_some();
        let editing = v.selected().is_some();
        let basic = f.auth == Auth::Basic;
        let save_label = if v.busy {
            "Please wait…"
        } else if request && f.access != Access::Off {
            "Save & continue"
        } else if editing {
            "Save changes"
        } else {
            "Save to Vault"
        };
        let visibility = div()
            .id("vault-visibility")
            .icon_button(if f.visible { "Hide" } else { "Show" })
            .size(px(34.))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover(|s| s.bg(theme::hover_strong()))
            .child(icon(
                if f.visible {
                    IconName::EyeOff
                } else {
                    IconName::Eye
                },
                19.,
                theme::text_secondary(),
            ))
            .on_click(cx.listener(|app, _, _, cx| {
                if let Some(f) = app.vault.as_mut().and_then(|v| v.form.as_mut()) {
                    f.visible = !f.visible;
                    f.secret
                        .update(cx, |field, cx| field.set_masked(!f.visible, cx));
                    cx.notify();
                }
            }));
        let secret = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(caption(if f.access == Access::Postgres {
                "PostgreSQL connection URL"
            } else if basic {
                "Password"
            } else {
                "API key"
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().min_w_0().flex_1().child(f.secret.clone()))
                    .child(visibility),
            )
            .when(editing, |el| {
                el.child(caption("Leave blank to keep the saved value."))
            });
        let mut fields = div().flex().flex_col().gap(px(14.));
        if f.expanded {
            fields = fields
                .child(
                    field("Variable name", &f.name)
                        .child(caption("Uppercase letters, digits and underscores")),
                )
                .child(field("Label (optional)", &f.label));
        }
        fields = fields.child(secret);
        if basic && f.access != Access::Postgres && (f.expanded || f.access == Access::Https) {
            let label = if f.access == Access::Https {
                "Username for HTTP Basic"
            } else {
                "Username (optional)"
            };
            fields = fields.child(field(label, &f.username));
        }
        if f.expanded {
            fields = fields.child(field("Hint for the bot (optional)", &f.hint));
        } else {
            fields = fields.child(
                div()
                    .id("vault-options")
                    .button("Edit details")
                    .cursor_pointer()
                    .text_color(theme::text_secondary())
                    .child(format!("{} · Edit details", f.name.read(cx).text()))
                    .on_click(cx.listener(|app, _, _, cx| {
                        if let Some(f) = app.vault.as_mut().and_then(|v| v.form.as_mut()) {
                            f.expanded = true;
                            cx.notify();
                        }
                    })),
            );
        }
        let modes = [
            (Access::Off, "Off"),
            (Access::Https, "HTTPS"),
            (Access::Postgres, "PostgreSQL"),
        ]
        .into_iter()
        .map(|(mode, label)| {
            compact_button(
                format!("vault-use-{label}"),
                label,
                (mode == f.access).then(|| self.effective_accent()),
                !v.busy,
                cx.listener(move |app, _, _, cx| {
                    if let Some(f) = app.vault.as_mut().and_then(|v| v.form.as_mut()) {
                        f.access = mode;
                        if mode != Access::Https {
                            f.computer = false;
                        }
                        cx.notify();
                    }
                }),
            )
        });
        fields = fields.child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(caption("Bot access"))
                .child(div().flex().flex_wrap().gap(px(8.)).children(modes)),
        );
        if f.access == Access::Https {
            fields = fields.child(field("Exact HTTPS URL (GET)", &f.endpoint));
            if !basic {
                let modes = [Auth::Bearer, Auth::ApiKey].into_iter().map(|auth| {
                    let accent = (auth == f.auth).then(|| self.effective_accent());
                    compact_button(
                        format!("auth-{auth:?}"),
                        auth_name(auth),
                        accent,
                        true,
                        cx.listener(move |app, _, _, cx| {
                            if let Some(f) = app.vault.as_mut().and_then(|v| v.form.as_mut()) {
                                f.auth = auth;
                                cx.notify();
                            }
                        }),
                    )
                });
                fields = fields.child(div().flex().gap(px(8.)).children(modes));
            }
            fields = fields.child(caption("Boots sends the credential to this URL and shares the JSON response, label and hint with the model."))
                .child(div().id("vault-computer")
                    .control(gpui::Role::CheckBox, "Also allow a protected computer variable")
                    .aria_toggled(if f.computer { gpui::Toggled::True } else { gpui::Toggled::False }).flex().items_center().gap(px(8.)).cursor_pointer()
                    .child(icon(if f.computer { IconName::SquareCheck } else { IconName::Square },19.,theme::text_primary()))
                    .child("Also allow a protected computer variable")
                    .on_click(cx.listener(|app,_,_,cx| {
                        if let Some(f) = app.vault.as_mut().and_then(|v| v.form.as_mut()) {
                            f.computer = !f.computer;
                            cx.notify();
                        }
                    })));
        } else if f.access == Access::Postgres {
            fields = fields.child(caption("Use a public TLS database. The bot can run SQL with this account’s permissions. The model sees results, labels and hints."));
        } else {
            fields = fields.child(caption(
                "Stored in Vault only. The bot cannot use this item.",
            ));
        }
        if f.access == Access::Postgres || (f.access == Access::Https && f.computer) {
            fields = fields.child(caption("Only use a trusted Docker host. It receives the credential. An admin must enable Vault connections in Settings → Computers."));
        }
        let footer = div()
            .mt(px(6.))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(8.))
            .child(compact_button(
                "vault-cancel",
                "Cancel",
                None,
                !v.busy,
                cx.listener(|app, _, w, cx| app.vault_back(w, cx)),
            ))
            .child(primary(
                "vault-save",
                save_label,
                v.can_save(cx),
                cx.listener(|app, _, _, cx| app.save_vault(cx)),
            ));
        fields.child(footer)
    }
}

#[test]
fn vault_request_names_are_safe_identifiers() {
    for title in [
        "",
        "💡",
        "123",
        "Test password",
        "Česká služba",
        &"long name ".repeat(20),
    ] {
        assert!(vault::valid_name(&suggested_name(title, Auth::Basic)));
    }
    assert_eq!(
        suggested_name("Sample API key", Auth::Bearer),
        "SAMPLE_API_KEY"
    );
}
