//! The Memory dialog: what a bot remembers.

use crate::a11y::Control;
use crate::{
    app::{BootsApp, Overlay, SettingsTab},
    icons::{IconName, icon},
    motion::Frame,
    runtime, theme,
    widgets::{compact_button, danger_button, modal_close, panel},
};
use boots_client::{CreateMemoryRequest, MemoryView};
use gpui::{Context, FontWeight, Window, div, prelude::*, px};

#[derive(Default)]
pub(crate) struct MemoryUi {
    pub(crate) bot: String,
    items: Vec<MemoryView>,
    shared: Option<String>,
    loading: bool,
    failed: bool,
    busy: bool,
    confirm: Option<String>,
    editing: Option<MemoryView>,
    generation: u64,
    request: u64,
}

fn category(item: &MemoryView) -> &'static str {
    match item.category.as_str() {
        "preference" => "Preference",
        "project" => "Project",
        "instruction" => "Instruction",
        _ => "Fact",
    }
}

fn matches(item: &MemoryView, bot: &str, query: &str) -> bool {
    item.bot_id.as_deref().is_none_or(|id| id == bot)
        && (query.is_empty()
            || item.content.to_lowercase().contains(query)
            || category(item).to_lowercase().contains(query))
}

impl BootsApp {
    pub(crate) fn reset_memory(&mut self, cx: &mut Context<Self>) {
        self.memory = MemoryUi {
            generation: self.memory.generation + 1,
            ..Default::default()
        };
        self.new_memory_field.update(cx, |f, cx| f.clear(cx));
        self.memory_search.update(cx, |f, cx| f.clear(cx));
    }

    pub(crate) fn open_current_memory(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_bot_id.clone() {
            self.open_memory(id, window, cx);
        }
    }

    pub(crate) fn open_memory(&mut self, bot: String, window: &mut Window, cx: &mut Context<Self>) {
        self.prepare_modal();
        if self.memory.bot != bot {
            self.reset_memory(cx);
            self.memory.bot = bot;
        }
        self.memory.confirm = None;
        self.memory_search.update(cx, |f, cx| f.clear(cx));
        self.overlay = Overlay::Memory;
        window.focus(&self.settings_focus, cx);
        self.refresh_memory(cx);
        cx.notify();
    }

    pub(crate) fn refresh_memory(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else { return };
        self.memory.request += 1;
        let (generation, request) = (self.memory.generation, self.memory.request);
        let bot = self.memory.bot.clone();
        self.memory.loading = true;
        self.memory.failed = false;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move {
                let (items, instructions) = futures::join!(
                    client.list_memories(Some(&bot)),
                    client.get_custom_instructions()
                );
                Ok((items?, instructions.ok()))
            })
            .await;
            let _ = this.update(cx, |app, cx| {
                let m = &mut app.memory;
                if (generation, request) != (m.generation, m.request) {
                    return;
                }
                m.loading = false;
                match result {
                    Ok((items, shared)) => {
                        m.items = items;
                        m.shared = shared;
                    }
                    Err(_) => m.failed = true,
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn change_memory(&mut self, delete: Option<String>, cx: &mut Context<Self>) {
        if self.memory.busy {
            return;
        }
        let Ok(client) = self.client() else { return };
        let content = self.new_memory_field.read(cx).text().trim().to_owned();
        if delete.is_none() {
            if content.is_empty() {
                return;
            }
            if content.chars().count() > 500 {
                self.show_error("Use up to 500 characters", cx);
                return;
            }
        }
        let bot = self.memory.bot.clone();
        let generation = self.memory.generation;
        let editing = self.memory.editing.clone();
        self.memory.busy = true;
        self.memory.confirm = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let target = delete.clone();
            let text = content.clone();
            let result = runtime::run(async move {
                if let Some(id) = target {
                    client.delete_memory(&id).await?;
                } else if let Some(item) = editing {
                    client.edit_memory(&item.id, &item.content, &text).await?;
                } else {
                    client
                        .create_memory(&CreateMemoryRequest {
                            bot_id: Some(bot),
                            content: text,
                            category: Some("fact".into()),
                        })
                        .await?;
                }
                Ok(())
            })
            .await;
            let _ = this.update(cx, |app, cx| {
                if app.memory.generation != generation {
                    return;
                }
                app.memory.busy = false;
                if result.is_err() {
                    if app.memory.editing.is_some() {
                        app.show_error("Save failed. Cancel and refresh to check for changes.", cx);
                    } else {
                        app.show_error("Couldn’t update memory. Try again.", cx);
                    }
                } else {
                    if delete.is_none() {
                        app.memory.editing = None;
                        app.new_memory_field.update(cx, |f, cx| {
                            if f.text().trim() == content {
                                f.clear(cx)
                            }
                        });
                        app.memory_search.update(cx, |f, cx| f.clear(cx));
                    }
                    app.refresh_memory(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_memory_modal(&self, frame: Frame, cx: &Context<Self>) -> impl IntoElement {
        let m = &self.memory;
        let bot = self.bots.iter().find(|b| b.id == m.bot);
        let name = bot.map(|b| b.name.as_str()).unwrap_or("Bot");
        let accent = bot
            .and_then(|b| b.accent_color.as_deref())
            .and_then(theme::parse_hex_color)
            .unwrap_or_else(|| self.effective_accent());
        let query = self.memory_search.read(cx).text().trim().to_lowercase();
        let items: Vec<_> = m
            .items
            .iter()
            .filter(|item| matches(item, &m.bot, &query))
            .collect();
        let shared = m.shared.as_deref().unwrap_or("").trim();
        let owned = bot.is_some_and(|b| b.owned);
        let show_shared = bot.is_some_and(|b| !b.shared)
            && !shared.is_empty()
            && shared.to_lowercase().contains(&query);
        let empty = if query.is_empty() {
            "No memories saved yet. Ask this bot to remember something."
        } else {
            "No matching memories."
        };
        let rows = items.iter().map(|item| {
            let id = item.id.clone();
            let edit_item = (*item).clone();
            let confirm = m.confirm.as_ref() == Some(&id);
            let scope = if item.bot_id.is_none() {
                "All bots"
            } else {
                name
            };
            let date = chrono::DateTime::from_timestamp(item.updated_at, 0)
                .unwrap_or_default()
                .with_timezone(&chrono::Local);
            panel()
                .p(px(14.))
                .gap(px(7.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .child(
                            div()
                                .min_w(px(0.))
                                .truncate()
                                .text_size(px(12.))
                                .text_color(theme::text_secondary())
                                .child(format!(
                                    "{scope} · {} · {}{}",
                                    category(item),
                                    date.format("%d %b %Y"),
                                    if item.from_chat { " · From chat" } else { "" }
                                )),
                        )
                        .when(owned && !m.busy && m.editing.is_none(), |el| {
                            el.child(compact_button(
                                format!("edit-{id}"),
                                "Edit",
                                None,
                                true,
                                cx.listener(move |app, _, _, cx| {
                                    if !app.new_memory_field.read(cx).text().is_empty() {
                                        app.show_toast("Save or clear your draft first.", cx);
                                        return;
                                    }
                                    app.memory.confirm = None;
                                    app.memory.editing = Some(edit_item.clone());
                                    app.new_memory_field.update(cx, |f, cx| {
                                        f.set_content(edit_item.content.clone(), cx)
                                    });
                                    cx.notify();
                                }),
                            ))
                        })
                        .when(owned && !m.busy && m.editing.is_none(), |el| {
                            el.child(
                                div()
                                    .id(format!("forget-{id}"))
                                    .icon_button(if confirm { "Keep" } else { "Forget" })
                                    .p(px(4.))
                                    .cursor_pointer()
                                    .rounded_full()
                                    .hover(|s| s.bg(theme::danger_bg()))
                                    .on_click(cx.listener(move |app, _, _, cx| {
                                        app.memory.confirm =
                                            if confirm { None } else { Some(id.clone()) };
                                        cx.notify();
                                    }))
                                    .child(icon(
                                        if confirm {
                                            IconName::X
                                        } else {
                                            IconName::Trash
                                        },
                                        16.,
                                        theme::text_secondary(),
                                    )),
                            )
                        }),
                )
                .child(div().line_height(px(20.)).child(item.content.clone()))
                .when(confirm, |el| {
                    let id = item.id.clone();
                    el.child(div().flex().justify_end().child(danger_button(
                        format!("forget-confirm-{id}"),
                        if item.bot_id.is_none() {
                            "Delete for all bots"
                        } else {
                            "Delete memory"
                        },
                        cx.listener(move |app, _, _, cx| app.change_memory(Some(id.clone()), cx)),
                    )))
                })
        });
        let content = div()
            .id("memory-panel")
            .track_focus(&self.settings_focus)
            .size_full()
            .max_w(px(560.))
            .max_h(px(610.))
            .bg(theme::modal_bg())
            .text_color(theme::text_primary())
            .rounded(px(20.))
            .shadow_xl()
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .p(px(20.))
                    .flex_shrink_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(icon(IconName::Brain, 22., theme::text_secondary()))
                            .child(
                                div()
                                    .flex_1()
                                    .truncate()
                                    .text_size(px(20.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(format!("Memory · {name}")),
                            )
                            .child(compact_button(
                                "memory-refresh",
                                if m.loading { "Loading…" } else { "Refresh" },
                                None,
                                !m.loading && !m.busy,
                                cx.listener(|app, _, _, cx| app.refresh_memory(cx)),
                            ))
                            .child(modal_close(
                                "memory-close",
                                cx.listener(|app, _, _, cx| {
                                    app.overlay = Overlay::None;
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(self.memory_search.clone()),
            )
            .child(
                div()
                    .id("memory-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px(px(20.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .pb(px(10.))
                            .when(m.failed, |el| {
                                el.child(
                                    div()
                                        .text_color(theme::danger_text())
                                        .child("Couldn’t load memories. Try Refresh."),
                                )
                            })
                            .when(
                                !m.failed && !m.loading && items.is_empty() && !show_shared,
                                |el| {
                                    el.child(div().text_color(theme::text_secondary()).child(empty))
                                },
                            )
                            .children(rows)
                            .when(show_shared, |el| {
                                el.child(
                                    panel()
                                        .p(px(14.))
                                        .gap(px(10.))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .text_size(px(12.))
                                                        .text_color(theme::text_secondary())
                                                        .child("All bots · Custom instructions"),
                                                )
                                                .child(compact_button(
                                                    "open-custom-instructions",
                                                    "Edit",
                                                    None,
                                                    true,
                                                    cx.listener(|app, _, window, cx| {
                                                        app.open_settings(
                                                            SettingsTab::Account,
                                                            window,
                                                            cx,
                                                        )
                                                    }),
                                                )),
                                        )
                                        .child(shared.to_owned()),
                                )
                            })
                            .when(!m.loading && !m.failed && m.shared.is_none(), |el| {
                                el.child(
                                    div()
                                        .text_color(theme::text_secondary())
                                        .child("Custom instructions unavailable."),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap(px(8.))
                    .p(px(20.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(self.new_memory_field.clone()),
                    )
                    .when(m.editing.is_some(), |el| {
                        el.child(compact_button(
                            "memory-cancel",
                            "Cancel",
                            None,
                            !m.busy,
                            cx.listener(|app, _, _, cx| {
                                app.memory.editing = None;
                                app.new_memory_field.update(cx, |f, cx| f.clear(cx));
                                cx.notify();
                            }),
                        ))
                    })
                    .child(compact_button(
                        "memory-add",
                        match &m.editing {
                            Some(item) if item.bot_id.is_none() => "Save for all bots",
                            Some(_) => "Save",
                            None => "Add",
                        },
                        Some(accent),
                        !m.busy,
                        cx.listener(|app, _, _, cx| app.change_memory(None, cx)),
                    )),
            );
        frame.surface(
            div()
                .id("memory-backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .bg(theme::modal_backdrop())
                .flex()
                .items_center()
                .justify_center()
                .p(px(18.))
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|app, _, _, cx| {
                    app.overlay = Overlay::None;
                    cx.stop_propagation();
                    cx.notify();
                }))
                .child(frame.panel(content)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_includes_shared_facts_and_excludes_other_bots() {
        let mut item = MemoryView {
            id: "sample".into(),
            bot_id: Some("a".into()),
            content: "Mám rád češtinu".into(),
            category: "preference".into(),
            has_embedding: false,
            from_chat: false,
            created_at: 1,
            updated_at: 1,
        };
        assert!(matches(&item, "a", "mám"));
        assert!(matches(&item, "a", "preference"));
        assert!(!matches(&item, "a", "project"));
        assert!(!matches(&item, "b", ""));
        item.bot_id = None;
        assert!(matches(&item, "b", "češtinu"));
    }
}
