use crate::a11y::{Control, Role};
use crate::{
    app::{BootsApp, Overlay},
    avatars::{Avatar, AvatarMotion},
    icons::{IconName, icon},
    motion::Feedback,
    runtime, theme,
    widgets::{
        compact_button, danger_button, fade_bottom, fade_top, modal_close, panel,
        rail_section_header,
    },
};
use boots_client::{LiveEvent, Routine, RoutineRun};
use gpui::{Context, FontWeight, Hsla, div, prelude::*, px, rgb};
use std::time::Duration;

#[derive(Default)]
pub(crate) struct RoutineUi {
    pub(crate) chat_refresh: Option<futures::channel::mpsc::Sender<LiveEvent>>,
    items: Vec<Routine>,
    selected: Option<String>,
    runs: Option<Vec<RoutineRun>>,
    error: bool,
    history_error: bool,
    confirm: bool,
    busy: bool,
    refresh: u64,
    history: u64,
}

impl RoutineUi {
    fn for_bot<'a>(&'a self, bot: &'a str) -> impl Iterator<Item = &'a Routine> {
        self.items.iter().filter(move |r| r.bot_id == bot)
    }

    pub(crate) fn unread_for_bot(&self, bot: &str) -> bool {
        self.for_bot(bot)
            .any(|r| r.unread && r.delivery_seq.is_some())
    }

    pub(crate) fn unread_for_chat(&self, session: &str) -> bool {
        self.items
            .iter()
            .any(|r| r.unread && delivery(r, session).is_some())
    }

    pub(crate) fn reset(&mut self) {
        *self = Self {
            refresh: self.refresh + 1,
            history: self.history + 1,
            ..Self::default()
        };
    }
}

fn delivery(item: &Routine, session: &str) -> Option<i64> {
    item.delivery_seq
        .filter(|_| item.session_id.as_deref() == Some(session))
}

pub(crate) fn trigger_notice(
    title: &str,
    started_at: i64,
    label: &'static str,
    color: gpui::Hsla,
) -> impl IntoElement {
    let local = chrono::DateTime::from_timestamp(started_at, 0)
        .unwrap_or_default()
        .with_timezone(&chrono::Local);
    let time = if local.date_naive() == chrono::Local::now().date_naive() {
        local.format("%H:%M")
    } else {
        local.format("%d %b, %H:%M")
    };
    let rule = || div().flex_1().h(px(1.)).bg(theme::border_subtle());
    div()
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(7.))
        .pb(px(12.))
        .text_size(px(theme::CAPTION))
        .line_height(px(18.))
        .text_color(theme::text_secondary())
        .child(rule())
        .child(icon(IconName::Clock, 16., color))
        .child(div().flex_shrink_0().child(format!("{label} ·")))
        .child(
            div()
                .min_w(px(0.))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::text_primary())
                .child(title.to_owned()),
        )
        .child(div().flex_shrink_0().child(format!("· {time}")))
        .child(rule())
}

fn routine_status(item: &Routine) -> (&'static str, IconName, Hsla, Hsla) {
    let blue = theme::unread_blue();
    let blue_bg = rgb(0x182b41).into();
    if item.queued {
        ("Queued", IconName::Clock, blue, blue_bg)
    } else if item.status.as_deref() == Some("running") {
        ("Running…", IconName::Loader, blue, blue_bg)
    } else if item.paused {
        (
            "Paused",
            IconName::PlayerPause,
            theme::text_secondary(),
            theme::elevated(),
        )
    } else if item.next.is_some() {
        ("Scheduled", IconName::Clock, blue, blue_bg)
    } else if item.status.as_deref() == Some("failed") {
        (
            "Failed",
            IconName::AlertCircle,
            theme::danger_text(),
            theme::danger_bg(),
        )
    } else if item.delivery_seq.is_some() {
        (
            "Delivered",
            IconName::Check,
            theme::pr_open_green(),
            rgb(0x143329).into(),
        )
    } else {
        (
            "Finished",
            IconName::Check,
            theme::text_secondary(),
            theme::elevated(),
        )
    }
}

fn summary(item: &Routine) -> String {
    if !item.queued
        && !item.paused
        && item.status.as_deref() != Some("running")
        && let Some(next) = &item.next
    {
        return next.clone();
    }
    routine_status(item).0.into()
}

fn date_text(date: &str) -> String {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map(|day| day.format("%-d %b %Y").to_string())
        .unwrap_or_else(|_| date.to_owned())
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
        "monthly" => format!("Monthly from {}", date_text(&s.start)),
        _ => date_text(&s.start),
    };
    let end = s
        .until
        .as_deref()
        .map(|d| format!(" until {}", date_text(d)))
        .unwrap_or_default();
    format!("{day} at {}{end} · {}", s.times.join(", "), s.timezone)
}

fn detail_row(glyph: IconName, label: &'static str, value: String) -> gpui::Div {
    div()
        .flex()
        .flex_shrink_0()
        .py(px(12.))
        .text_size(px(theme::LABEL))
        .line_height(px(21.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .w(px(118.))
                .h(px(21.))
                .flex_shrink_0()
                .text_color(theme::text_secondary())
                .child(icon(glyph, 17., theme::text_secondary()))
                .child(label),
        )
        .child(div().min_w(px(0.)).flex_1().child(value))
}

fn routine_details(item: &Routine) -> impl IntoElement {
    let spec = &item.spec;
    let schedule = &spec.schedule;
    let next = item
        .next
        .as_deref()
        .filter(|_| !item.paused && (schedule.repeat != "once" || schedule.times.len() > 1));
    let divider = || div().flex_shrink_0().h(px(1.)).bg(theme::border_subtle());
    panel()
        .px(px(16.))
        .child(detail_row(
            IconName::CalendarEvent,
            "Schedule",
            schedule_text(item),
        ))
        .when_some(next, |el, next| {
            let time = next
                .split_once(' ')
                .map(|(day, time)| format!("{} at {time}", date_text(day)))
                .unwrap_or_else(|| next.to_owned());
            el.child(divider())
                .child(detail_row(IconName::Clock, "Next run", time))
        })
        .child(divider())
        .child(detail_row(
            IconName::Message,
            if spec.reminder { "Message" } else { "Task" },
            spec.prompt.clone(),
        ))
        .when(!spec.reminder, |el| {
            let access = if spec.write_tools.is_empty() {
                "Read only".into()
            } else {
                format!(
                    "Write access · {}",
                    spec.write_tools.join(", ").replace('_', " ")
                )
            };
            el.child(divider())
                .child(detail_row(IconName::ShieldCheck, "Access", access))
        })
}

fn run_status<'a>(item: &Routine, run: &'a RoutineRun) -> (&'a str, IconName, Hsla) {
    match run.status.as_str() {
        "failed" => ("Failed", IconName::AlertCircle, theme::danger_text()),
        "running" => ("Running…", IconName::Loader, theme::unread_blue()),
        "done" if item.run_id == Some(run.id) && item.delivery_seq.is_some() => (
            "Delivered to chat",
            IconName::CircleCheck,
            theme::pr_open_green(),
        ),
        "done" => ("Completed", IconName::CircleCheck, theme::pr_open_green()),
        _ => (
            run.status.as_str(),
            IconName::Clock,
            theme::text_secondary(),
        ),
    }
}

fn run_row(item: &Routine, run: &RoutineRun) -> gpui::Div {
    let time = chrono::DateTime::from_timestamp(run.started_at, 0)
        .unwrap_or_default()
        .with_timezone(&chrono::Local);
    let (label, glyph, color) = run_status(item, run);
    let repeated = item.spec.reminder && run.status == "done" && run.result == item.spec.prompt;
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .py(px(11.))
        .gap(px(4.))
        .text_size(px(theme::LABEL))
        .line_height(px(21.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(icon(glyph, 17., color))
                .child(
                    div()
                        .flex_1()
                        .font_weight(FontWeight::MEDIUM)
                        .child(label.to_owned()),
                )
                .child(
                    div()
                        .text_color(theme::text_secondary())
                        .text_size(px(theme::CAPTION))
                        .child(time.format("%-d %b %Y · %H:%M").to_string()),
                ),
        )
        .when(!repeated && !run.result.is_empty(), |el| {
            el.child(
                div()
                    .pl(px(25.))
                    .text_color(theme::text_secondary())
                    .child(run.result.clone()),
            )
        })
}

fn routine_action(
    id: &'static str,
    label: &'static str,
    glyph: IconName,
    accent: Option<Hsla>,
    enabled: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let fg = if !enabled {
        theme::text_muted()
    } else if accent.is_some() {
        theme::user_bubble_text()
    } else {
        theme::text_primary()
    };
    div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(6.))
        .px(px(14.))
        .h(px(34.))
        .rounded_full()
        .text_size(px(theme::CAPTION))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(icon(glyph, 16., fg))
        .child(label)
        .readable(Role::Button, label)
        .when(enabled, |el| el.button(label).cursor_pointer().on_click(on_click))
        .feedback(
            accent
                .filter(|_| enabled)
                .map(theme::accent_surface)
                .unwrap_or_else(theme::elevated),
            accent
                .map(theme::accent_button)
                .unwrap_or_else(theme::hover_strong),
            enabled,
        )
}

impl BootsApp {
    pub(crate) fn running_routine_notices(&self, accent: gpui::Hsla) -> Vec<gpui::AnyElement> {
        let Some(sid) = self.session_id.as_deref() else {
            return Vec::new();
        };
        let Some(bot) = self.selected_bot().filter(|b| b.owned && !b.shared) else {
            return Vec::new();
        };
        self.routines
            .for_bot(&bot.id)
            .filter(|item| {
                item.status.as_deref() == Some("running") && item.session_id.as_deref() == Some(sid)
            })
            .filter_map(|item| {
                let run = item.run_id?;
                if self
                    .messages
                    .iter()
                    .any(|m| m.routine.as_ref().is_some_and(|t| t.run_id == run))
                {
                    return None;
                }
                Some(
                    div()
                        .pt(px(16.))
                        .flex_shrink_0()
                        .child(trigger_notice(
                            &item.spec.title,
                            item.started_at?,
                            "Routine running…",
                            accent,
                        ))
                        .into_any_element(),
                )
            })
            .collect()
    }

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
                // A socket event may have arrived during a local stream or a reconnect.
                // Reuse the normal ordered chat refresh without switching chats or clearing a draft.
                if !app.streaming
                    && let Some(sid) = app.session_id.as_deref()
                    && let Some(item) = items
                        .iter()
                        .find(|r| delivery(r, sid).is_some_and(|seq| !app.has_routine_message(seq)))
                    && let Some(tx) = &mut app.routines.chat_refresh
                {
                    let _ = tx.try_send(LiveEvent::Chat {
                        bot_id: item.bot_id.clone(),
                        session_id: sid.to_owned(),
                        deleted: false,
                    });
                }
                if !app.routines.error
                    && !(app.overlay == Overlay::Routine && app.routines.history_error)
                    && app.routines.items == items
                {
                    return;
                }
                app.routines.error = false;
                if app.chat_at_bottom()
                    && items.iter().any(|r| {
                        r.status.as_deref() == Some("running") && r.session_id == app.session_id
                    })
                {
                    app.chat_scroll.scroll_to_bottom();
                }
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

    fn has_routine_message(&self, seq: i64) -> bool {
        self.messages
            .binary_search_by_key(&Some(seq), |m| m.seq)
            .is_ok_and(|idx| self.messages[idx].routine.is_some())
    }

    pub(crate) fn mark_visible_routines_read(&mut self, cx: &mut Context<Self>) {
        let Some(sid) = self.session_id.as_deref() else {
            return;
        };
        if self.streaming || !self.routines.unread_for_chat(sid) {
            return;
        }
        let seen: Vec<_> = self
            .routines
            .items
            .iter()
            .filter_map(|item| {
                if item.unread && self.has_routine_message(delivery(item, sid)?) {
                    Some((item.id.clone(), item.run_id?))
                } else {
                    None
                }
            })
            .collect();
        for (id, run) in seen {
            self.mark_routine_read(id, run, cx);
        }
    }

    fn mark_routine_read(&mut self, id: String, run: i64, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else { return };
        if let Some(item) = self.routines.items.iter_mut().find(|r| r.id == id) {
            item.unread = false;
        }
        cx.spawn(async move |_, _| {
            let _ =
                runtime::run(
                    async move { client.control_routine(&id, &format!("read-{run}")).await },
                )
                .await;
        })
        .detach();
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
                        {
                            app.mark_routine_read(item.id.clone(), last.id, cx);
                        }
                        app.routines.history_error = false;
                        app.routines.runs = Some(runs);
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
                    app.show_error(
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
        let Some(bot) = self.selected_bot().filter(|b| b.owned) else {
            return div().into_any_element();
        };
        let mut items = self.routines.for_bot(&bot.id).peekable();
        let empty = items.peek().is_none();
        if bot.shared && empty {
            return div().into_any_element();
        }
        let add = (!bot.shared).then(|| {
            div()
                .id("new-routine")
                .button("Add a routine")
                .text_size(px(theme::CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(self.effective_accent())
                .cursor_pointer()
                .on_click(cx.listener(|app, _, window, cx| app.draft_routine(None, window, cx)))
                .child("+ Add")
                .into_any_element()
        });
        let hint = if self.routines.error {
            Some("Couldn’t refresh routines")
        } else if bot.shared {
            Some("While this bot is shared, results stay in your private routine history.")
        } else if empty {
            Some("Ask for a reminder or recurring task in chat.")
        } else {
            None
        };
        let card = panel()
            .when_some(hint, |el, hint| {
                el.child(
                    div()
                        .px(px(12.))
                        .py(px(10.))
                        .text_size(px(theme::CAPTION))
                        .line_height(px(18.))
                        .text_color(if self.routines.error { theme::danger_text() } else { theme::text_secondary() })
                        .child(hint),
                )
            })
            .children(items.map(|item| {
                let id = item.id.clone();
                div()
                    .id(format!("routine-{id}"))
                    .button(item.spec.title.clone())
                    .w_full()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(11.))
                    .cursor_pointer()
                    .hover(|s| s.bg(theme::surface_card_hover()))
                    .on_click(cx.listener(move |app, _, window, cx| {
                        app.prepare_modal();
                        app.overlay = Overlay::Routine;
                        app.routines.selected = Some(id.clone());
                        app.routines.history_error = false;
                        app.routines.runs = None;
                        app.routines.confirm = false;
                        window.focus(&app.settings_focus, cx);
                        app.refresh_history(cx);
                        cx.notify();
                    }))
                    .child(icon(IconName::Clock, 17., theme::text_muted()))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .w_full()
                                    .truncate()
                                    .line_height(px(18.))
                                    .text_size(px(theme::CAPTION))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text_primary())
                                    .child(item.spec.title.clone()),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .truncate()
                                    .line_height(px(18.))
                                    .text_size(px(12.5))
                                    .text_color(theme::text_secondary())
                                    .child(summary(item)),
                            ),
                    )
                    .when(item.unread, |el| {
                        el.child(div().size(px(8.)).rounded_full().bg(theme::unread_blue()))
                    })
            }));
        div()
            .w_full()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .child(rail_section_header("Routines", add))
            .child(card)
            .into_any_element()
    }

    fn routine_header(&self, item: &Routine, cx: &Context<Self>) -> impl IntoElement {
        let (status, glyph, fg, bg) = routine_status(item);
        let kind = match (item.spec.schedule.repeat.as_str(), item.spec.reminder) {
            ("weekly", true) => "Weekly reminder",
            ("daily", true) => "Daily reminder",
            ("monthly", true) => "Monthly reminder",
            (_, true) => "Reminder",
            ("weekly", false) => "Weekly task",
            ("daily", false) => "Daily task",
            ("monthly", false) => "Monthly task",
            (_, false) => "Task",
        };
        let bot = self.selected_bot().filter(|b| b.id == item.bot_id);
        let name = bot.map(|b| b.name.as_str()).unwrap_or("Bot");
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(12.))
            .px(px(22.))
            .pt(px(22.))
            .pb(px(10.))
            .when(bot.is_some(), |el| {
                el.child(Avatar::new(
                    self.selected_bot_shape(),
                    self.selected_bot_raw_accent(),
                    44.,
                    AvatarMotion::Static,
                ))
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        div()
                            .line_clamp(2)
                            .text_ellipsis()
                            .text_size(px(21.))
                            .line_height(px(27.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(item.spec.title.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::CAPTION))
                            .line_height(px(19.))
                            .text_color(theme::text_secondary())
                            .child(format!("{name} · {kind}")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap(px(5.))
                    .px(px(10.))
                    .h(px(26.))
                    .bg(bg)
                    .rounded_full()
                    .text_color(fg)
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(theme::CAPTION))
                    .child(icon(glyph, 15., fg))
                    .child(status),
            )
            .child(modal_close(
                "routine-close",
                cx.listener(|app, _, _, cx| {
                    app.overlay = Overlay::None;
                    cx.notify();
                }),
            ))
    }

    fn routine_history(
        &self,
        item: &Routine,
        private: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let runs = self.routines.runs.as_deref().unwrap_or_default();
        let mut history = div().flex().flex_col().flex_shrink_0().mt(px(18.)).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .mb(px(6.))
                .child(
                    div()
                        .text_size(px(theme::CHAT_TEXT))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Recent runs"),
                )
                .when_some(
                    item.session_id.clone().filter(|_| private),
                    |el, session| {
                        el.child(
                            div()
                                .id("open-routine-chat")
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .rounded(theme::radius_md())
                                .px(px(7.))
                                .py(px(4.))
                                .text_size(px(theme::CAPTION))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text_secondary())
                                .child("Open chat")
                                .child(icon(IconName::ArrowUpRight, 15., theme::text_secondary()))
                                .when(self.streaming, |el| el.opacity(0.5))
                                .when(!self.streaming, |el| {
                                    el.button("Open chat").cursor_pointer()
                                        .hover(|s| s.bg(theme::surface_card_hover()))
                                        .on_click(cx.listener(move |app, _, _, cx| {
                                            app.overlay = Overlay::None;
                                            app.open_existing_session(&session, cx);
                                            cx.notify();
                                        }))
                                }),
                        )
                    },
                ),
        );
        if self.routines.history_error || runs.is_empty() {
            let (message, color) = if self.routines.history_error {
                ("Couldn’t refresh history. Retrying…", theme::danger_text())
            } else if self.routines.runs.is_none() {
                ("Loading history…", theme::text_secondary())
            } else {
                ("No runs yet.", theme::text_secondary())
            };
            history = history.child(div().py(px(10.)).text_color(color).child(message));
        }
        history.when(!runs.is_empty(), |el| {
            el.child(
                panel()
                    .px(px(16.))
                    .children(runs.iter().enumerate().map(|(i, run)| {
                        run_row(item, run).when(i > 0, |row| {
                            row.border_t_1().border_color(theme::border_subtle())
                        })
                    })),
            )
        })
    }

    fn routine_footer(&self, item: &Routine, private: bool, cx: &Context<Self>) -> gpui::Div {
        let busy = self.routines.busy || item.status.as_deref() == Some("running") || item.queued;
        let footer = div()
            .flex()
            .flex_shrink_0()
            .min_h(px(67.))
            .items_center()
            .gap(px(8.))
            .px(px(22.))
            .py(px(16.))
            .border_t_1()
            .border_color(theme::border_card());
        if self.routines.confirm && !busy {
            return footer
                .child(div().flex_1().child("Delete this routine and its history?"))
                .child(compact_button(
                    "cancel-routine-delete",
                    "Cancel",
                    None,
                    true,
                    cx.listener(|app, _, _, cx| {
                        app.routines.confirm = false;
                        cx.notify();
                    }),
                ))
                .child(danger_button(
                    "confirm-routine-delete",
                    "Confirm delete",
                    cx.listener(|app, _, _, cx| app.control_routine("delete", cx)),
                ));
        }
        let bot_id = item.bot_id.clone();
        let title = item.spec.title.clone();
        footer
            .when(!busy, |el| {
                el.child(
                    div()
                        .id("delete-routine")
                        .button("Delete routine")
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(8.))
                        .h(px(32.))
                        .rounded(theme::radius_md())
                        .text_size(px(theme::CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::danger_text())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::danger_bg()))
                        .child(icon(IconName::Trash, 16., theme::danger_text()))
                        .child("Delete")
                        .on_click(cx.listener(|app, _, _, cx| app.control_routine("delete", cx))),
                )
            })
            .child(div().flex_1())
            .when(item.next.is_some(), |el| {
                let (action, label, glyph) = if item.paused {
                    ("resume", "Resume", IconName::PlayerPlay)
                } else {
                    ("pause", "Pause", IconName::PlayerPause)
                };
                el.child(routine_action(
                    "pause-routine",
                    label,
                    glyph,
                    None,
                    !busy,
                    cx.listener(move |app, _, _, cx| app.control_routine(action, cx)),
                ))
            })
            .child(routine_action(
                "edit-routine",
                "Edit in chat",
                IconName::Pencil,
                None,
                !busy && private,
                cx.listener(move |app, _, w, cx| {
                    app.draft_routine(Some((bot_id.clone(), title.clone())), w, cx)
                }),
            ))
            .child(routine_action(
                "run-routine",
                "Run now",
                IconName::PlayerPlay,
                Some(self.effective_accent()),
                !busy,
                cx.listener(|app, _, _, cx| app.control_routine("run", cx)),
            ))
    }

    pub(crate) fn render_routine_modal(
        &self,
        frame: crate::motion::Frame,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let Some(item) = self.selected_routine() else {
            return div().into_any_element();
        };
        let private = self
            .selected_bot()
            .is_some_and(|b| b.id == item.bot_id && !b.shared);
        let content = div()
            .id("routine-panel")
            .track_focus(&self.settings_focus)
            .w_full()
            .max_w(px(556.))
            .max_h(px(590.))
            .min_h(px(0.))
            .rounded(px(20.))
            .bg(theme::modal_bg())
            .border_1()
            .border_color(theme::border_card())
            .text_color(theme::text_primary())
            .shadow_lg()
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(self.routine_header(item, cx))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .min_h(px(0.))
                    .child(
                        div()
                            .id("routine-history")
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .px(px(22.))
                            .pt(px(12.))
                            .pb(px(20.))
                            .child(routine_details(item))
                            .child(self.routine_history(item, private, cx)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .child(fade_top(theme::modal_bg(), 12.)),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .child(fade_bottom(theme::modal_bg(), 20.)),
                    ),
            )
            .child(self.routine_footer(item, private, cx));
        let backdrop = div()
            .id("routine-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(theme::modal_backdrop())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .p(px(20.))
            .on_click(cx.listener(|app, _, _, cx| {
                app.overlay = Overlay::None;
                cx.notify();
                cx.stop_propagation();
            }))
            .child(frame.panel(content));
        frame.surface(backdrop).into_any_element()
    }
}

#[cfg(test)]
fn test_reminder() -> Routine {
    serde_json::from_value(serde_json::json!({
        "id":"greeting", "bot_id":"boots", "session_id":"original", "run_id":42,
        "spec":{"title":"Pozdrav", "prompt":"Ahoj!", "reminder":true, "write_tools":[],
            "schedule":{"repeat":"once", "timezone":"Europe/Prague", "start":"2026-12-22",
                "times":["13:00"], "weekdays":[]}},
        "paused":false, "queued":false, "unread":true, "status":"done"
    }))
    .unwrap()
}

#[test]
fn routine_detail_shows_dates_and_confirmed_delivery_only() {
    let mut item = test_reminder();
    assert_eq!(schedule_text(&item), "22 Dec 2026 at 13:00 · Europe/Prague");
    let mut run = RoutineRun {
        id: 42,
        started_at: 0,
        status: "done".into(),
        result: item.spec.prompt.clone(),
    };
    assert_eq!(run_status(&item, &run).0, "Completed");
    item.delivery_seq = Some(3);
    assert_eq!(run_status(&item, &run).0, "Delivered to chat");
    run.id = 41;
    assert_eq!(run_status(&item, &run).0, "Completed");
    run.status = "failed".into();
    assert_eq!(run_status(&item, &run).0, "Failed");

    item.spec.schedule.repeat = "weekly".into();
    item.spec.schedule.weekdays = vec![1, 5];
    item.spec.schedule.until = Some("2027-01-15".into());
    item.next = Some("2026-12-25 13:00 CET".into());
    assert_eq!(
        schedule_text(&item),
        "Mon, Fri at 13:00 until 15 Jan 2027 · Europe/Prague"
    );
    assert_eq!(routine_status(&item).0, "Scheduled");
    item.paused = true;
    assert_eq!(routine_status(&item).0, "Paused");
}

#[test]
fn routine_delivery_and_unread_state_belong_to_one_bot_and_chat() {
    let mut ui = RoutineUi::default();
    let mut reminder = test_reminder();
    assert_eq!(summary(&reminder), "Finished");
    reminder.delivery_seq = Some(3);
    assert_eq!(summary(&reminder), "Delivered");
    ui.items.push(reminder);
    assert_eq!(ui.for_bot("boots").count(), 1);
    assert_eq!(ui.for_bot("trilobit").count(), 0);
    assert!(ui.unread_for_bot("boots") && ui.unread_for_chat("original"));
    assert!(!ui.unread_for_bot("trilobit") && !ui.unread_for_chat("other"));
    ui.items[0].unread = false;
    assert!(!ui.unread_for_bot("boots") && !ui.unread_for_chat("original"));
}
