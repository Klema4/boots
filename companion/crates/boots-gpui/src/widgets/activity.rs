//! What a bot did before its answer: tools, memory and steps.

use crate::a11y::Control;
use super::{ToolActivity, icons, motion, theme};
use gpui::{AnimationExt, App, ClickEvent, FontWeight, Hsla, Window, div, prelude::*, px, rgb};

pub(super) fn error_text() -> Hsla {
    rgb(0xffaaa4).into()
}

pub(super) fn error_bg() -> Hsla {
    rgb(0x371f21).into()
}

#[derive(Default)]
pub(super) struct Activity<'a> {
    notices: Vec<(&'a ToolActivity, usize)>,
    pub steps: Vec<&'a ToolActivity>,
}

impl<'a> Activity<'a> {
    pub fn from_calls(calls: &'a [ToolActivity]) -> Self {
        let mut activity = Self::default();
        for call in calls {
            // ToolStarted carries a provisional ok flag. Only announce completed work.
            if !call.done || !matches!(call.tool.as_str(), "save_memory" | "manage_routines") {
                activity.steps.push(call);
            } else if call.ok && call.tool == "manage_routines" && call.summary == "Routines" {
                continue;
            } else if let Some((_, count)) = activity.notices.iter_mut().find(|(prev, _)| {
                prev.tool == call.tool && prev.summary == call.summary && prev.ok == call.ok
            }) {
                *count += 1;
            } else {
                activity.notices.push((call, 1));
            }
        }
        activity
    }

    pub fn has_notices(&self) -> bool {
        !self.notices.is_empty()
    }

    fn notice_label(&self, call: &ToolActivity, count: usize) -> String {
        if call.tool == "save_memory" {
            let mixed = self
                .notices
                .iter()
                .any(|(other, _)| other.tool == call.tool && other.ok != call.ok);
            if mixed && !call.ok {
                return format!("{count} not saved");
            }
            if mixed || count > 1 {
                let noun = if count == 1 { "memory" } else { "memories" };
                let result = if call.ok { "saved" } else { "not saved" };
                return format!("{count} {noun} {result}");
            }
        }
        if count == 1 {
            call.summary.clone()
        } else {
            format!("{} ×{count}", call.summary)
        }
    }

    pub fn notices(
        &self,
        idx: usize,
        on_memory: impl Fn(&ClickEvent, &mut Window, &mut App) + Clone + 'static,
    ) -> gpui::Div {
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(
                self.notices
                    .iter()
                    .enumerate()
                    .map(|(index, (call, count))| {
                        let memory = call.tool == "save_memory";
                        let label = self.notice_label(call, *count);
                        let (icon, fg, bg): (_, Hsla, Hsla) = if !call.ok {
                            (icons::IconName::AlertCircle, error_text(), error_bg())
                        } else if memory {
                            (
                                icons::IconName::CircleCheck,
                                rgb(0x83dfba).into(),
                                rgb(0x162e25).into(),
                            )
                        } else {
                            (
                                icons::IconName::Clock,
                                rgb(0xa6caff).into(),
                                rgb(0x1c293b).into(),
                            )
                        };
                        div()
                            .id(format!("notice-{idx}-{index}"))
                            .max_w(gpui::relative(1.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(10.))
                            .bg(bg)
                            .text_size(px(theme::CAPTION))
                            .line_height(px(18.))
                            .text_color(fg)
                            .child(icons::icon(icon, 15., fg))
                            .child(div().min_w(px(0.)).child(label))
                            .when(memory && call.ok, |el| {
                                el.cursor_pointer()
                                    .button("View memory")
                                    .hover(|s| s.bg(rgb(0x204535)))
                                    .focus_visible(|s| s.bg(rgb(0x204535)))
                                    .on_click(on_memory.clone())
                                    .child(div().mx(px(3.)).w(px(1.)).h(px(13.)).bg(rgb(0x39614f)))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::text_primary())
                                            .child("View"),
                                    )
                                    .child(icons::icon(
                                        icons::IconName::ArrowUpRight,
                                        13.,
                                        theme::text_primary(),
                                    ))
                            })
                            .with_animation(
                                format!("tool-notice-{idx}-{index}"),
                                motion::fade(180),
                                |el, progress| el.opacity(progress),
                            )
                    }),
            )
    }

    pub fn details(&self, idx: usize, pending: bool, accent: Hsla) -> impl IntoElement {
        let single_app = self
            .steps
            .iter()
            .all(|call| call.connector == self.steps[0].connector);
        div()
            .p(px(10.))
            .rounded(px(10.))
            .bg(theme::surface_card())
            .max_w(gpui::relative(1.))
            .flex()
            .flex_col()
            .gap(px(7.))
            .children(self.steps.iter().map(|call| {
                let (icon, color) = if !call.done && pending {
                    (icons::IconName::Plug, accent)
                } else if call.done && call.ok {
                    (icons::IconName::Check, theme::pr_open_green())
                } else {
                    (icons::IconName::AlertCircle, error_text())
                };
                let label =
                    if (single_app && !call.summary.is_empty()) || call.tool == "message_bot" {
                        call.summary.clone()
                    } else {
                        format!("{} · {}", call.connector, call.summary)
                    };
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(icons::icon(icon, 15., color))
                    .child(div().min_w(px(0.)).child(label))
            }))
            .with_animation(format!("tool-steps-{idx}"), motion::fade(160), |el, t| {
                el.opacity(t)
            })
    }
}

pub(super) fn missing_reply() -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .py(px(5.))
        .rounded(px(10.))
        .bg(error_bg())
        .text_color(error_text())
        .text_size(px(theme::CAPTION))
        .line_height(px(18.))
        .child(icons::icon(icons::IconName::AlertCircle, 15., error_text()))
        .child("No reply received")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(tool: &str, summary: &str, ok: bool) -> ToolActivity {
        ToolActivity {
            tool: tool.into(),
            connector: "Boots".into(),
            done: true,
            ok,
            summary: summary.into(),
        }
    }

    #[test]
    fn memory_results_are_counted_once_and_excluded_from_steps() {
        let mut calls = vec![call("save_memory", "Memory saved", true); 4];
        calls.push(call("save_memory", "Memory not saved", false));
        let activity = Activity::from_calls(&calls);
        assert!(activity.steps.is_empty());
        let labels: Vec<_> = activity
            .notices
            .iter()
            .map(|(call, count)| activity.notice_label(call, *count))
            .collect();
        assert_eq!(labels, ["4 memories saved", "1 not saved"]);
    }

    #[test]
    fn pending_calls_are_not_successes_and_tool_details_survive() {
        let calls = [
            ToolActivity {
                done: false,
                ..call("save_memory", "Saving", true)
            },
            call("manage_routines", "Routines", true),
            call("manage_routines", "Routine request failed", false),
            call("search", "Search files", false),
        ];
        let activity = Activity::from_calls(&calls);
        assert_eq!(activity.notices.len(), 1);
        assert_eq!(activity.notices[0].0.summary, "Routine request failed");
        assert_eq!(activity.steps.len(), 2);
        assert!(!activity.steps[0].done);
        assert_eq!(activity.steps[1].tool, "search");
    }
}
