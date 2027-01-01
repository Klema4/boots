//! People on the server: invitations, registration and who can use a bot.

use crate::a11y::{Control, Role};
use crate::{
    app::BootsApp,
    icons::{IconName, icon},
    line_input::LineInput,
    runtime, theme,
    widgets::{compact_button, panel, settings_group_title, sidebar_search_input, toggle_switch},
};
use boots_client::{Bot, Member};
use gpui::{AnimationExt, ClipboardItem, Context, Entity, FontWeight, Hsla, div, prelude::*, px};
use serde_json::{Value, json};

pub(crate) const SEARCH_THRESHOLD: usize = 5;

pub(crate) struct SharingUi {
    pub(crate) search: Entity<LineInput>,
    pub(crate) confirm_global: bool,
    pub(crate) confirm_registration: bool,
    saving_registration: bool,
    request: u64,
    loading: bool,
    saving: bool,
    failed: bool,
}

impl SharingUi {
    pub(crate) fn new(cx: &mut Context<BootsApp>) -> Self {
        let search = cx.new(|cx| LineInput::search("Find a member by name or ID…", cx));
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        Self {
            search,
            confirm_global: false,
            confirm_registration: false,
            saving_registration: false,
            request: 0,
            loading: false,
            saving: false,
            failed: false,
        }
    }
}

fn filtered_members<'a>(members: &'a [Member], bot: &str, query: &str) -> Vec<&'a Member> {
    let mut people: Vec<_> = members
        .iter()
        .filter(|m| {
            query.is_empty()
                || m.name.to_lowercase().contains(query)
                || m.id.to_lowercase().contains(query)
        })
        .collect();
    people.sort_by_key(|m| (!m.me, !m.shares.iter().any(|id| id == bot)));
    people
}

impl BootsApp {
    pub(crate) fn admin(&self) -> bool {
        self.members.iter().any(|m| m.me && m.admin)
    }
    pub(crate) fn load_members(&mut self, cx: &mut Context<Self>) {
        let Ok(c) = self.client() else { return };
        let account = self.creds.as_ref().map(|c| c.paired_at.clone());
        self.sharing.request += 1;
        let request = self.sharing.request;
        self.sharing.loading = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move { c.members().await }).await;
            let _ = this.update(cx, |app, cx| {
                if app.creds.as_ref().map(|c| &c.paired_at) != account.as_ref() {
                    return;
                }
                if app.sharing.request != request {
                    return;
                }
                app.sharing.loading = false;
                app.sharing.failed = result.is_err();
                cx.notify();
                if let Ok(members) = result {
                    if let Some(me) = members.iter().find(|m| m.me)
                        && !app
                            .members
                            .iter()
                            .any(|old| old.me && old.avatar == me.avatar && old.name == me.name)
                    {
                        app.avatar = me.avatar.clone();
                        app.prefs.display_name = me.name.clone();
                        app.display_name_field
                            .update(cx, |f, cx| f.set_content(me.name.clone(), cx));
                    }
                    let was_admin = app.admin();
                    app.members = members;
                    if app.registration().is_none_or(|setting| setting.public) {
                        app.sharing.confirm_registration = false;
                    }
                    if !was_admin && app.admin() {
                        app.detect_lab(cx);
                    }
                }
            });
        })
        .detach();
    }
    pub(crate) fn update_members(
        &mut self,
        bot: Option<String>,
        body: Value,
        cx: &mut Context<Self>,
    ) {
        let Ok(c) = self.client() else { return };
        let account = self.creds.as_ref().map(|c| c.paired_at.clone());
        let sharing = bot.is_some();
        if let Some(id) = &bot {
            if self.sharing.saving || !self.selected_bot().is_some_and(|b| b.owned && &b.id == id) {
                return;
            }
            self.sharing.saving = true;
            cx.notify();
        }
        cx.spawn(async move |this, cx| {
            let result =
                runtime::run(async move { c.update_members(bot.as_deref(), body).await }).await;
            let _ = this.update(cx, |app, cx| {
                if app.creds.as_ref().map(|c| &c.paired_at) != account.as_ref() {
                    return;
                }
                if sharing {
                    app.sharing.saving = false;
                    cx.notify();
                }
                match result {
                    Ok(()) => {
                        app.start_load_bots(cx);
                        if !sharing {
                            app.show_toast("Saved", cx);
                        }
                    }
                    Err(_) if sharing => {
                        app.start_load_bots(cx);
                        app.show_error(
                            "Couldn’t update access. Check your connection and permissions.",
                            cx,
                        );
                    }
                    Err(e) => app.show_error(format!("Couldn't save changes: {e}"), cx),
                }
            });
        })
        .detach();
    }
    fn invite(&mut self, device: bool, cx: &mut Context<Self>) {
        let Ok(c) = self.client() else { return };
        let account = self.creds.as_ref().map(|c| c.paired_at.clone());
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move { c.invite(device).await }).await;
            let _ = this.update(cx, |app, cx| {
                if app.creds.as_ref().map(|c| &c.paired_at) != account.as_ref() {
                    return;
                }
                match result {
                    Ok(code) => {
                        cx.write_to_clipboard(ClipboardItem::new_string(code));
                        app.show_toast(
                            if device {
                                "Device code copied · Valid for 15 minutes"
                            } else {
                                "Invitation copied · Valid for 24 hours"
                            },
                            cx,
                        );
                    }
                    Err(e) => app.show_error(format!("Couldn’t create code: {e}"), cx),
                }
            });
        })
        .detach();
    }
    pub(crate) fn profile_avatars(&self, accent: Hsla, cx: &Context<Self>) -> impl IntoElement {
        div().flex().flex_wrap().gap(px(5.)).children(
            ["👤", "🐱", "🐶", "🦊", "🐼", "🐸", "🐙", "🐝"]
                .into_iter()
                .enumerate()
                .map(|(i, a)| {
                    div()
                        .id(("avatar", i))
                        .choice(Role::RadioButton, format!("Avatar {a}"), self.avatar == a)
                        .size(px(34.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .child(a)
                        .on_click(cx.listener(move |app, _, _, cx| {
                            app.avatar = a.into();
                            cx.notify();
                        }))
                        .with_spring(
                            ("profile-avatar", i),
                            crate::motion::response(self.avatar == a),
                            move |el, t| {
                                let color = theme::accent_button(accent).opacity(t.clamp(0., 1.));
                                el.bg(theme::elevated().blend(color))
                            },
                        )
                }),
        )
    }
    fn registration(&self) -> Option<boots_client::RegistrationSettings> {
        self.members.iter().find(|m| m.me && m.admin)?.registration
    }

    fn set_registration(&mut self, public: bool, cx: &mut Context<Self>) {
        if self.sharing.saving_registration || !self.admin() {
            return;
        }
        let Ok(client) = self.client() else { return };
        let account = self.creds.as_ref().map(|c| c.paired_at.clone());
        self.sharing.confirm_registration = false;
        self.sharing.saving_registration = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move { client.set_registration(public).await }).await;
            let _ = this.update(cx, |app, cx| {
                if app.creds.as_ref().map(|c| &c.paired_at) != account.as_ref() {
                    return;
                }
                app.sharing.saving_registration = false;
                match result {
                    Ok(()) => {
                        if let Some(setting) = app
                            .members
                            .iter_mut()
                            .find(|m| m.me)
                            .and_then(|m| m.registration.as_mut())
                        {
                            setting.public = public;
                        }
                    }
                    Err(e) => app.show_error(format!("Couldn't change registration: {e}"), cx),
                }
                app.load_members(cx);
            });
        })
        .detach();
    }

    fn registration_control(&self, accent: Hsla, cx: &Context<Self>) -> gpui::Div {
        let block = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .pb(px(12.))
            .border_b_1()
            .border_color(theme::border_subtle());
        if self.sharing.failed {
            return block
                .child("Couldn't check registration.")
                .child(compact_button(
                    "retry-registration",
                    "Retry",
                    None,
                    true,
                    cx.listener(|app, _, _, cx| app.load_members(cx)),
                ));
        }
        let Some(settings) = self.registration() else {
            return block.child("Update Boots server to change registration here.");
        };
        let public = settings.public;
        let busy = self.sharing.saving_registration;
        let description = if busy {
            "Saving…"
        } else if !public {
            "Private · New members need an invitation."
        } else if settings.password_required {
            "Public · Anyone with the server password can join."
        } else {
            "Public · Anyone with the server address can join."
        };
        block.child(div().flex().items_center().gap(px(12.))
            .child(icon(if public { IconName::World } else { IconName::Lock }, 20., theme::text_primary()))
            .child(div().flex_1().min_w(px(0.))
                .child(div().font_weight(FontWeight::MEDIUM).text_color(theme::text_primary())
                    .child("Public registration"))
                .child(div().child(description)))
            .child(toggle_switch("public-registration", "Public registration", public, accent,
                cx.listener(move |app, _, _, cx| {
                    if busy { return; }
                    if public {
                        app.set_registration(false, cx);
                    } else {
                        app.sharing.confirm_registration = !app.sharing.confirm_registration;
                        cx.notify();
                    }
                }))))
            .when(self.sharing.confirm_registration && !public, |el| {
                el.child(if settings.password_required {
                    "Anyone with the server password can join, use server credits and see bots shared with everyone."
                } else {
                    "Anyone with the server address can join, use server credits and see bots shared with everyone."
                })
                .child(div().flex().flex_wrap().justify_end().gap(px(8.))
                    .child(compact_button("cancel-registration", "Cancel", None, true,
                        cx.listener(|app, _, _, cx| {
                            app.sharing.confirm_registration = false;
                            cx.notify();
                        })))
                    .child(compact_button("enable-registration", "Allow registration", Some(accent), true,
                        cx.listener(|app, _, _, cx| app.set_registration(true, cx)))))
            })
    }

    pub(crate) fn invitations(&self, accent: Hsla, cx: &Context<Self>) -> impl IntoElement {
        let card = || {
            panel()
                .p(px(14.))
                .gap(px(10.))
                .text_size(px(13.))
                .text_color(theme::text_secondary())
        };
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .when(self.admin(), |el| {
                el.child(settings_group_title("Server access"))
                    .child(card()
                        .child(self.registration_control(accent, cx))
                        .child("Send the server address and invitation privately. The recipient has 24 hours to create a separate account with a private bot.")
                        .child(compact_button("invite", "Copy invitation", Some(accent), true,
                            cx.listener(|app, _, _, cx| app.invite(false, cx)))))
            })
            .child(settings_group_title("Your other computer"))
            .child(card()
                .child("Device codes grant full access to your account. Keep yours private. It expires in 15 minutes.")
                .child(compact_button("device", "Copy my device code", None, true,
                    cx.listener(|app, _, _, cx| app.invite(true, cx)))))
    }

    pub(crate) fn render_sharing(&self, bot: &Bot, cx: &Context<Self>) -> gpui::Div {
        let accent = self.effective_accent();
        let note = |glyph, text: &'static str| {
            div()
                .flex()
                .items_start()
                .gap(px(9.))
                .text_size(px(theme::CAPTION))
                .text_color(theme::text_secondary())
                .child(
                    div()
                        .pt(px(2.))
                        .child(icon(glyph, 16., theme::text_secondary())),
                )
                .child(div().flex_1().min_w(px(0.)).child(text))
        };
        let details = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(note(
                IconName::Messages,
                "Members see past and future chats, attachments and bot memories.",
            ))
            .child(note(
                IconName::Lock,
                "Shared chats don’t use personal instructions, account memories or connectors.",
            ));
        let body = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(16.))
            .child(details);
        if !bot.owned {
            return body.child(panel().p(px(15.)).gap(px(4.))
                .child(div().font_weight(FontWeight::MEDIUM).child("Your access"))
                .child(div().text_size(px(theme::CAPTION)).text_color(theme::text_secondary())
                    .child("You can start chats, reply and add memories. Only the owner can change settings or share this bot.")));
        }
        let admin = self.admin();
        let query = self.sharing.search.read(cx).text().trim().to_lowercase();
        let people = filtered_members(&self.members, &bot.id, &query);
        let only_owner = self.members.iter().all(|m| m.me);
        let busy = self.sharing.saving || self.sharing.failed || self.sharing.loading;
        let reload = div()
            .id("reload-members")
            .flex()
            .items_center()
            .gap(px(5.))
            .px(px(8.))
            .py(px(4.))
            .rounded(theme::radius_md())
            .text_size(px(theme::CAPTION))
            .text_color(theme::text_secondary())
            .child(icon(IconName::Refresh, 15., theme::text_secondary()))
            .child(if self.sharing.saving {
                "Saving…"
            } else if self.sharing.loading {
                "Refreshing…"
            } else {
                "Refresh"
            })
            .when(!self.sharing.loading && !self.sharing.saving, |el| {
                el.button("Refresh members").cursor_pointer()
                    .hover(|s| s.bg(theme::surface_card_hover()))
                    .on_click(cx.listener(|app, _, _, cx| app.load_members(cx)))
            });
        let mut content = body
            .when(admin, |el| el.child(self.server_access(bot, busy, cx)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(theme::CHAT_TEXT))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Server members")
                            .when(!self.sharing.failed && !self.members.is_empty(), |el| {
                                el.flex().items_center().gap(px(7.)).child(
                                    div()
                                        .rounded_full()
                                        .bg(theme::surface_card())
                                        .text_size(px(12.))
                                        .px(px(7.))
                                        .text_color(theme::text_secondary())
                                        .child(self.members.len().to_string()),
                                )
                            }),
                    )
                    .child(reload),
            );
        if self.sharing.failed {
            return content.child(
                panel()
                    .p(px(15.))
                    .text_color(theme::danger_text())
                    .child("Couldn’t load members. Refresh to try again."),
            );
        }
        if self.members.is_empty() {
            return content.child(div().text_color(theme::text_secondary()).child(
                if self.sharing.loading {
                    "Loading members…"
                } else {
                    "No server members found."
                },
            ));
        }
        if self.members.len() > SEARCH_THRESHOLD || !query.is_empty() {
            content = content.child(div().mt(px(-10.)).mx(px(-12.)).child(sidebar_search_input(
                self.sharing.search.clone(),
                cx.listener(|app, _, _, cx| app.sharing.search.update(cx, |f, cx| f.clear(cx))),
            )));
        }
        let list = panel()
            .mt(px(-10.))
            .when(people.is_empty(), |el| {
                el.child(
                    div()
                        .p(px(15.))
                        .text_color(theme::text_secondary())
                        .child("No matching members."),
                )
            })
            .children(people.into_iter().enumerate().map(|(i, m)| {
                self.member_row(bot, m, busy, cx).when(i != 0, |row| {
                    row.border_t_1().border_color(theme::border_card())
                })
            }));
        content.child(list).when(query.is_empty() && (admin || only_owner), |el| {
            let note = if !admin {
                "Ask an admin to invite someone to the server."
            } else if bot.is_global {
                "Send the server URL with the code. New members get access to this bot automatically."
            } else {
                "Send the server URL with the code. Once they join, choose Share next to their name."
            };
            el.child(
                div().flex().items_center().gap(px(12.))
                    .child(div().min_w(px(0.)).flex_1()
                        .child(div().font_weight(FontWeight::MEDIUM)
                            .child(if admin { "Invite to server" } else { "You’re the only member here" }))
                        .child(div().text_size(px(theme::CAPTION)).line_height(px(18.)).text_color(theme::text_secondary()).child(note)))
                    .when(admin, |el| {
                        el.child(compact_button(
                            "bot-invite", "Copy invite code", Some(accent), true,
                            cx.listener(|app, _, _, cx| app.invite(false, cx)),
                        ))
                    }),
            )
        })
    }

    fn server_access(&self, bot: &Bot, busy: bool, cx: &Context<Self>) -> gpui::Div {
        let global = bot.is_global;
        let id = bot.id.clone();
        let accent = self.effective_accent();
        let confirming = self.sharing.confirm_global && !global;
        let description = if global {
            "Turning this off keeps access for people you added directly."
        } else {
            "Includes everyone here now and anyone who joins later."
        };
        panel()
            .p(px(14.))
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .size(px(36.))
                            .rounded_full()
                            .bg(theme::elevated())
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(IconName::World, 20., theme::text_primary())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child("Everyone on this server"),
                            )
                            .child(
                                div()
                                    .text_size(px(theme::CAPTION))
                                    .text_color(theme::text_secondary())
                                    .child(description),
                            ),
                    )
                    .child(toggle_switch(
                        "share-server",
                        "Share with everyone on the server",
                        global,
                        accent,
                        cx.listener(move |app, _, _, cx| {
                            if busy {
                                return;
                            }
                            if global {
                                app.update_members(Some(id.clone()), json!({"global":false}), cx);
                            } else {
                                app.sharing.confirm_global = !confirming;
                                cx.notify();
                            }
                        }),
                    )),
            )
            .when(confirming && !busy, |el| {
                let id = bot.id.clone();
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .pt(px(12.))
                        .border_t_1()
                        .border_color(theme::border_subtle())
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(theme::CAPTION))
                                .min_w(px(0.))
                                .child("Share all chat history with the server?"),
                        )
                        .child(compact_button(
                            "cancel-global",
                            "Cancel",
                            None,
                            true,
                            cx.listener(|app, _, _, cx| {
                                app.sharing.confirm_global = false;
                                cx.notify();
                            }),
                        ))
                        .child(compact_button(
                            "confirm-global",
                            "Share with everyone",
                            Some(accent),
                            true,
                            cx.listener(move |app, _, _, cx| {
                                app.sharing.confirm_global = false;
                                app.update_members(Some(id.clone()), json!({"global":true}), cx)
                            }),
                        )),
                )
            })
    }

    fn member_row(&self, bot: &Bot, m: &Member, busy: bool, cx: &Context<Self>) -> gpui::Div {
        let direct = m.shares.contains(&bot.id);
        let access = if m.me {
            Some("Owner")
        } else if direct {
            Some("Direct access")
        } else {
            bot.is_global.then_some("Server access")
        };
        let member = m.id.clone();
        let id = bot.id.clone();
        let summary = if m.me { "You" } else if m.admin { "Admin" } else { "Member" };
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(11.))
            .px(px(14.))
            .py(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(36.))
                    .rounded_full()
                    .bg(theme::elevated())
                    .text_size(px(19.))
                    .child(m.avatar.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(m.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(theme::text_secondary())
                            .child(summary),
                    ),
            )
            .when_some(access, |row, access| {
                let fg = if m.me {
                    theme::text_secondary()
                } else {
                    theme::pr_open_green()
                };
                row.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .text_color(fg)
                        .text_size(px(theme::CAPTION))
                        .child(icon(
                            if m.me {
                                IconName::Crown
                            } else {
                                IconName::Check
                            },
                            15.,
                            fg,
                        ))
                        .child(access),
                )
            })
            .when(!m.me && !bot.is_global, |row| {
                row.child(compact_button(
                    format!("access-{member}"),
                    if direct { "Remove" } else { "Share" },
                    (!direct).then_some(self.effective_accent()),
                    !busy,
                    cx.listener(move |app, _, _, cx| {
                        app.sharing.confirm_global = false;
                        app.update_members(
                            Some(id.clone()),
                            json!({"member":member,"enabled":!direct}),
                            cx,
                        )
                    }),
                ))
            })
    }
}

#[test]
fn member_search_prioritizes_owner_and_only_this_bots_shares() {
    let member = |name: &str, id: &str, me: bool, shared: &str| Member {
        name: name.into(),
        id: id.into(),
        me,
        admin: false,
        registration: None,
        server_update: None,
        avatar: "🐱".into(),
        shares: vec![shared.into()],
    };
    let people = [
        member("Alex", "abc", false, "other"),
        member("Alex", "def", false, "boots"),
        member("Zoe", "xyz", true, "none"),
    ];
    let ids = |q| {
        filtered_members(&people, "boots", q)
            .into_iter()
            .map(|m| m.id.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(""), ["xyz", "def", "abc"]);
    assert_eq!(ids("alex"), ["def", "abc"]);
    assert_eq!(ids("bc"), ["abc"]);
    assert!(ids("absent").is_empty());
}
