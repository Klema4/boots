use crate::{
    app::{BootsApp, Overlay},
    icons::{IconName, icon},
    runtime, theme,
    widgets::{compact_button, danger_button, modal_close, sidebar_section_label},
};
use boots_client::{Routine, RoutineRun};
use gpui::{Context, FontWeight, div, prelude::*, px};
use std::time::Duration;

#[derive(Default)]
pub(crate) struct RoutineUi {
    items: Vec<Routine>,
    selected: Option<String>,
    runs: Vec<RoutineRun>,
    error: bool,
    history_error: bool,
    confirm: bool,
    busy: bool,
    refresh: u64,
    history: u64,
}

impl RoutineUi {
    pub(crate) fn reset(&mut self) {
        *self = Self {
            refresh: self.refresh + 1,
            history: self.history + 1,
            ..Self::default()
        };
    }
}

fn summary(item: &Routine) -> String {
    if item.queued {
        return "Queued".into();
    }
    if item.status.as_deref() == Some("running") {
        return "Running…".into();
    }
    if item.paused {
        return "Paused".into();
    }
    item.next.clone().unwrap_or_else(|| {
        if item.status.as_deref() == Some("failed") {
            "Failed"
        } else {
            "Finished"
        }
        .into()
    })
}

fn schedule_text(item: &Routine) -> String {
    let s = &item.spec.schedule;
    let day = match s.repeat.as_str() {
        "weekly" => s
            .weekdays
            .iter()
            .filter_map(|n| {
                ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
                    .get(n.saturating_sub(1) as usize)
                    .copied()
            })
            .collect::<Vec<_>>()
            .join(", "),
        "daily" => "Daily".to_string(),
        "monthly" => format!("Monthly from {}", s.start),
        _ => s.start.clone(),
    };
    let end = s
        .until
        .as_ref()
        .map(|d| format!(" until {d}"))
        .unwrap_or_default();
    format!("{day} · {} · {}{end}", s.times.join(", "), s.timezone)
}

impl BootsApp {
    pub(crate) fn watch_routines(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                if this.update(cx, |app, cx| app.refresh_routines(cx)).is_err() {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_secs(10))
                    .await;
            }
        })
        .detach();
    }

    pub(crate) fn refresh_routines(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else { return };
        self.routines.refresh += 1;
        let seq = self.routines.refresh;
        cx.spawn(async move |this, cx| {
            let res = runtime::run(async move { client.routines().await }).await;
            let _ = this.update(cx, |app, cx| {
                if seq != app.routines.refresh {
                    return;
                }
                let Ok(items) = res else {
                    if !app.routines.error {
                        app.routines.error = true;
                        cx.notify();
                    }
                    return;
                };
                if !app.routines.error
                    && !(app.overlay == Overlay::Routine && app.routines.history_error)
                    && app.routines.items == items
                {
                    return;
                }
                app.routines.error = false;
                app.routines.items = items;
                if app.overlay == Overlay::Routine {
                    if app.selected_routine().is_some() {
                        app.refresh_history(cx)
                    } else {
                        app.overlay = Overlay::None;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn selected_routine(&self) -> Option<&Routine> {
        self.routines
            .items
            .iter()
            .find(|r| Some(&r.id) == self.routines.selected.as_ref())
    }

    fn refresh_history(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.routines.selected.clone() else {
            return;
        };
        let Ok(client) = self.client() else { return };
        self.routines.history += 1;
        let seq = self.routines.history;
        cx.spawn(async move |this, cx| {
            let res = runtime::run(async move { client.routine_runs(&id).await }).await;
            let _ = this.update(cx, |app, cx| {
                if app.overlay != Overlay::Routine || seq != app.routines.history {
                    return;
                }
                match res {
                    Ok(runs) => {
                        if let Some(item) = app.selected_routine().filter(|r| r.unread)
                            && let Some(last) = runs.iter().find(|run| run.status != "running")
                            && let Ok(client) = app.client()
                        {
                            let id = item.id.clone();
                            let action = format!("read-{}", last.id);
                            cx.spawn(async move |_, _| {
                                let _ = runtime::run(async move {
                                    client.control_routine(&id, &action).await
                                })
                                .await;
                            })
                            .detach();
                            for r in &mut app.routines.items {
                                if Some(&r.id) == app.routines.selected.as_ref() {
                                    r.unread = false;
                                }
                            }
                        }
                        app.routines.history_error = false;
                        app.routines.runs = runs;
                    }
                    Err(_) => app.routines.history_error = true,
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn control_routine(&mut self, action: &'static str, cx: &mut Context<Self>) {
        if self.routines.busy {
            return;
        }
        if action == "delete" && !self.routines.confirm {
            self.routines.confirm = true;
            cx.notify();
            return;
        }
        let Some(id) = self.routines.selected.clone() else {
            return;
        };
        let Ok(client) = self.client() else { return };
        self.routines.busy = true;
        self.routines.confirm = false;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let target = id.clone();
            let res =
                runtime::run(async move { client.control_routine(&target, action).await }).await;
            let _ = this.update(cx, |app, cx| {
                app.routines.busy = false;
                if res.is_err() {
                    app.show_toast(
                        "Couldn’t change routine. Check its schedule or running status.",
                        cx,
                    );
                } else if action == "delete"
                    && app.routines.selected.as_ref() == Some(&id)
                    && app.overlay == Overlay::Routine
                {
                    app.overlay = Overlay::None;
                }
                app.refresh_routines(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_routine_list(&self, cx: &Context<Self>) -> gpui::AnyElement {
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(3.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pr(px(10.))
                    .child(sidebar_section_label("Routines"))
                    .child(
                        div()
                            .id("new-routine")
                            .mt(px(6.))
                            .p(px(4.))
                            .rounded_full()
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::hover_bg()))
                            .on_click(
                                cx.listener(|app, _, window, cx| {
                                    app.draft_routine(None, window, cx)
                                }),
                            )
                            .child(icon(IconName::Plus, 16., theme::text_secondary())),
                    ),
            )
            .when(self.routines.error, |el| {
                el.child(
                    div()
                        .px(px(8.))
                        .text_size(px(12.))
                        .text_color(theme::text_secondary())
                        .child("Couldn’t refresh routines"),
                )
            })
            .when(
                !self.routines.error && self.routines.items.is_empty(),
                |el| {
                    el.child(
                        div()
                            .px(px(8.))
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(theme::text_muted())
                            .child("Ask a bot to schedule a task in chat."),
                    )
                },
            )
            .children(self.routines.items.iter().map(|item| {
                let id = item.id.clone();
                let bot = self
                    .bots
                    .iter()
                    .find(|b| b.id == item.bot_id)
                    .map(|b| b.name.as_str())
                    .unwrap_or("Bot");
                div()
                    .id(format!("routine-{id}"))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(8.))
                    .py(px(8.))
                    .rounded(theme::radius_lg())
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::hover_bg()))
                    .on_click(cx.listener(move |app, _, window, cx| {
                        app.prepare_modal();
                        app.overlay = Overlay::Routine;
                        app.routines.selected = Some(id.clone());
                        app.routines.history_error = false;
                        app.routines.runs.clear();
                        app.routines.confirm = false;
                        window.focus(&app.settings_focus, cx);
                        app.refresh_history(cx);
                        cx.notify();
                    }))
                    .child(icon(IconName::Clock, 18., theme::text_secondary()))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child(item.spec.title.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(theme::text_secondary())
                                    .child(format!("{bot} · {}", summary(item))),
                            ),
                    )
                    .when(item.unread, |el| {
                        el.child(div().size(px(8.)).rounded_full().bg(theme::unread_blue()))
                    })
            }))
            .into_any_element()
    }

    pub(crate) fn render_routine_modal(
        &self,
        frame: crate::motion::Frame,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let Some(item) = self.selected_routine() else {
            return div().into_any_element();
        };
        let bot_id = item.bot_id.clone();
        let title = item.spec.title.clone();
        let busy = self.routines.busy || item.status.as_deref() == Some("running") || item.queued;
        let action = if item.paused { "resume" } else { "pause" };
        let access = if item.spec.reminder {
            "Reminder".into()
        } else if item.spec.write_tools.is_empty() {
            "Read only".into()
        } else {
            format!(
                "Write access · {}",
                item.spec.write_tools.join(", ").replace('_', " ")
            )
        };
        let name = self
            .bots
            .iter()
            .find(|b| b.id == bot_id)
            .map(|b| b.name.as_str())
            .unwrap_or("Bot");
        let backdrop = div()
            .id("routine-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(theme::modal_backdrop())
            .flex()
            .items_center()
            .justify_center()
            .p(px(20.))
            .on_click(cx.listener(|app, _, _, cx| {
                app.overlay = Overlay::None;
                cx.notify();
                cx.stop_propagation();
            }))
            .child(frame.panel(
                div()
                    .id("routine-panel")
                    .track_focus(&self.settings_focus)
                    .size_full()
                    .max_w(px(620.))
                    .max_h(px(570.))
                    .rounded(px(20.))
                    .bg(theme::modal_bg())
                    .text_color(theme::text_primary())
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .p(px(22.))
                            .flex_shrink_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(20.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title.clone()),
                            )
                            .child(modal_close(
                                "routine-close",
                                cx.listener(|app, _, _, cx| {
                                    app.overlay = Overlay::None;
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .id("routine-history")
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .px(px(22.))
                            .pb(px(20.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(12.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(5.))
                                            .p(px(16.))
                                            .rounded(theme::radius_card())
                                            .bg(theme::surface_card())
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(format!("{name} · {}", summary(item))),
                                            )
                                            .child(
                                                div()
                                                    .text_color(theme::text_secondary())
                                                    .child(schedule_text(item)),
                                            )
                                            .child(div().py(px(6.)).child(item.spec.prompt.clone()))
                                            .child(
                                                div()
                                                    .text_color(theme::text_secondary())
                                                    .text_size(px(12.))
                                                    .child(access),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(7.))
                                            .flex_wrap()
                                            .child(compact_button(
                                                "run-routine",
                                                "Run now",
                                                Some(self.effective_accent()),
                                                !busy,
                                                cx.listener(|app, _, _, cx| {
                                                    app.control_routine("run", cx)
                                                }),
                                            ))
                                            .when(item.next.is_some(), |el| {
                                                el.child(compact_button(
                                                    "pause-routine",
                                                    if item.paused { "Resume" } else { "Pause" },
                                                    None,
                                                    !busy,
                                                    cx.listener(move |app, _, _, cx| {
                                                        app.control_routine(action, cx)
                                                    }),
                                                ))
                                            })
                                            .child(compact_button(
                                                "edit-routine",
                                                "Edit in chat",
                                                None,
                                                !busy,
                                                cx.listener(move |app, _, w, cx| {
                                                    app.draft_routine(
                                                        Some((bot_id.clone(), title.clone())),
                                                        w,
                                                        cx,
                                                    )
                                                }),
                                            ))
                                            .when(!busy, |el| {
                                                el.child(danger_button(
                                                    "delete-routine",
                                                    if self.routines.confirm {
                                                        "Confirm delete"
                                                    } else {
                                                        "Delete"
                                                    },
                                                    cx.listener(|app, _, _, cx| {
                                                        app.control_routine("delete", cx)
                                                    }),
                                                ))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .mt(px(8.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Recent runs"),
                                    )
                                    .when(self.routines.history_error, |el| {
                                        el.child(
                                            div()
                                                .text_color(theme::danger_text())
                                                .child("Couldn’t refresh history. Retrying…"),
                                        )
                                    })
                                    .when(
                                        !self.routines.history_error
                                            && self.routines.runs.is_empty(),
                                        |el| {
                                            el.child(
                                                div()
                                                    .text_color(theme::text_secondary())
                                                    .child("No runs yet."),
                                            )
                                        },
                                    )
                                    .children(self.routines.runs.iter().map(|run| {
                                        let time =
                                            chrono::DateTime::from_timestamp(run.started_at, 0)
                                                .unwrap_or_default()
                                                .with_timezone(&chrono::Local);
                                        div()
                                            .bg(theme::surface_card())
                                            .rounded(theme::radius_card())
                                            .p(px(14.))
                                            .flex()
                                            .flex_col()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .text_size(px(12.))
                                                    .text_color(if run.status == "failed" {
                                                        theme::danger_text()
                                                    } else {
                                                        theme::text_secondary()
                                                    })
                                                    .child(format!(
                                                        "{} · {}",
                                                        time.format("%d %b %Y, %H:%M"),
                                                        run.status
                                                    )),
                                            )
                                            .child(run.result.clone())
                                    })),
                            ),
                    ),
            ));
        frame.surface(backdrop).into_any_element()
    }
}
