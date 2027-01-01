//! Groups of bots in the left panel and dragging between them.

use crate::a11y::Control;
use super::*;
use crate::avatars::{Avatar, AvatarMotion};
use crate::prefs::Sidebar;
use gpui::{Hsla, Pixels, Point};
use icons::IconName;
use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, PartialEq)]
pub(super) enum Moving {
    Bot(String),
    Group(String),
}

pub(super) struct DragSession {
    item: Moving,
    waiting: Option<(usize, Instant)>,
    expanded: Vec<usize>,
    last_frame: Instant,
}

impl DragSession {
    // Peeking never changes saved disclosure state. Only the drop target stays open.
    fn peek(&mut self, group: Option<usize>, window: &Window) {
        let Some(group) = group.filter(|g| !self.expanded.contains(g)) else {
            self.waiting = None;
            return;
        };
        match self.waiting {
            Some((index, start)) if index == group => {
                if start.elapsed() >= Duration::from_millis(480) {
                    self.expanded.push(group);
                    self.waiting = None;
                }
            }
            _ => self.waiting = Some((group, Instant::now())),
        }
        window.request_animation_frame();
    }
}

pub(super) struct Preview {
    offset: Point<Pixels>,
    name: String,
    avatar: Option<(BlobShape, Hsla)>,
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // GPUI places the view at the original row origin. Keep the badge just
        // below the pointer, even for a drag started at the far end of a row.
        div()
            .pl(self.offset.x + px(12.))
            .pt(self.offset.y + px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .max_w(px(216.))
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(theme::radius_lg())
                    .shadow_lg()
                    .bg(theme::popover_bg())
                    .border_1()
                    .border_color(theme::border_card())
                    .text_size(px(14.))
                    .text_color(theme::text_primary())
                    .font_weight(FontWeight::MEDIUM)
                    .child(if let Some((shape, color)) = self.avatar {
                        Avatar::new(shape, color, 24., AvatarMotion::Static).into_any_element()
                    } else {
                        icons::icon(IconName::Folder, 18., theme::text_secondary())
                            .into_any_element()
                    })
                    .child(div().min_w_0().truncate().child(self.name.clone())),
            )
    }
}

#[derive(Clone, Copy)]
enum Entry {
    Header(usize),
    Bot { slot: usize, index: usize },
}

#[derive(Clone, Copy)]
struct Row {
    group: usize,
    entry: Entry,
}

#[derive(Debug, PartialEq, Clone, Copy)]
struct Target {
    group: usize,
    slot: usize,
    line: usize,
}

// One flat row per scroll child. Use the same geometry for the marker and drop,
// including gaps and the empty space below the last bot.
fn destination(
    rows: &[Row],
    moving_group: bool,
    y: Pixels,
    bounds: impl Fn(usize) -> Option<Bounds<Pixels>>,
) -> Option<Target> {
    let last = rows.len().checked_sub(1)?;
    if moving_group {
        // A header is the handle. Crossing its midpoint must work even when
        // the rest of the group is taller than the viewport.
        let mut boundary = None;
        for (line, row) in rows.iter().enumerate() {
            if !matches!(row.entry, Entry::Header(_)) {
                continue;
            }
            boundary = Some(Target {
                group: row.group,
                slot: 0,
                line,
            });
            if y <= bounds(line)?.center().y {
                break;
            }
        }
        return boundary;
    }
    for (i, row) in rows.iter().enumerate() {
        let rect = bounds(i)?;
        if y > rect.bottom() + px(2.) && i != last {
            continue;
        }
        let (slot, line) = match row.entry {
            Entry::Header(_) => (0, i + 1),
            Entry::Bot { slot, .. } => {
                let after = usize::from(y >= rect.center().y);
                (slot + after, i + after)
            }
        };
        return Some(Target {
            group: row.group,
            slot,
            line,
        });
    }
    None
}

fn target_at(
    scroll: &ScrollHandle,
    rows: &[Row],
    moving: &Moving,
    mouse: Point<Pixels>,
) -> Option<Target> {
    if !scroll.bounds().contains(&mouse) {
        return None;
    }
    destination(
        rows,
        matches!(moving, Moving::Group(_)),
        mouse.y - scroll.offset().y,
        |i| scroll.bounds_for_item(i),
    )
}

fn scroll_edges(scroll: &ScrollHandle, window: &mut Window, elapsed: Duration) {
    let mouse = window.mouse_position();
    let bounds = scroll.bounds();
    if !bounds.contains(&mouse) {
        return;
    }
    let top = (px(40.) - (mouse.y - bounds.top())).max(px(0.));
    let bottom = (px(40.) - (bounds.bottom() - mouse.y)).max(px(0.));
    let offset = scroll.offset();
    let y = (offset.y + (top - bottom) * (15. * elapsed.as_secs_f32().min(0.035)))
        .clamp(-scroll.max_offset().y, px(0.));
    if y != offset.y {
        scroll.set_offset(point(offset.x, y));
        window.request_animation_frame();
    }
}

fn marker(bottom: bool, accent: Hsla) -> impl IntoElement {
    div()
        .absolute()
        .left(px(2.))
        .right(px(2.))
        .h(px(2.))
        .rounded_full()
        .bg(accent)
        .when(bottom, |d| d.bottom(px(-3.)))
        .when(!bottom, |d| d.top(px(-3.)))
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(-2.))
                .size(px(6.))
                .rounded_full()
                .bg(accent),
        )
}

impl BootsApp {
    fn sidebar_key(&self) -> &str {
        self.creds
            .as_ref()
            .map(|c| c.paired_at.as_str())
            .unwrap_or_default()
    }

    pub(super) fn groups(&self) -> &Sidebar {
        static EMPTY: std::sync::LazyLock<Sidebar> = std::sync::LazyLock::new(Sidebar::default);
        self.prefs
            .sidebars
            .get(self.sidebar_key())
            .unwrap_or(&EMPTY)
    }

    pub(super) fn groups_mut(&mut self) -> &mut Sidebar {
        let key = self.sidebar_key().to_owned();
        self.prefs.sidebars.entry(key).or_default()
    }

    pub(super) fn sync_groups(&mut self) {
        let key = self.sidebar_key().to_owned();
        self.prefs.sidebars.entry(key).or_default().sync(
            self.bots.iter().map(|b| b.id.as_str()),
            &mut self.prefs.bot_groups,
        );
    }

    pub(super) fn open_group_editor(
        &mut self,
        name: &str,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prepare_modal();
        self.bot_menu = Some(Layer::Group(name.into(), position));
        self.group_field
            .update(cx, |field, cx| field.set_content(name.to_owned(), cx));
        window.focus(&self.group_field.read(cx).focus_handle(cx), cx);
        cx.notify();
    }

    pub(super) fn scroll_to_group(&self, name: &str) {
        if let Some(i) = self.rows("").iter().position(|row| {
            matches!(row.entry, Entry::Header(_)) && self.groups().groups[row.group].name == name
        }) {
            self.sidebar_scroll.scroll_to_item(i);
        }
    }

    fn expanded(&self, group: usize) -> bool {
        !self.groups().groups[group].collapsed
            || self
                .sidebar_drag
                .as_ref()
                .is_some_and(|drag| drag.expanded.contains(&group))
    }

    fn header(
        &self,
        group: usize,
        count: usize,
        searching: bool,
        targeted: bool,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let groups = &self.groups().groups;
        if groups.len() == 1 {
            return sidebar_section_label("Workspace").into_any_element();
        }
        let section = &groups[group];
        let named = !section.name.is_empty();
        let name = section.name.clone();
        let label = if named {
            name.clone()
        } else {
            "Ungrouped".to_owned()
        };
        let menu_name = name.clone();
        let edit = name.clone();
        let hover_id = format!("group-header-{name}");
        let accent = self.effective_accent();
        let header = div()
            .id(hover_id.clone())
            .button(label.clone())
            .aria_expanded(self.expanded(group))
            .group(hover_id.clone())
            .h(px(32.))
            .w_full()
            .flex()
            .items_center()
            .gap(px(6.))
            .pl(px(6.))
            .pr(px(6.))
            .rounded(theme::radius_md())
            .text_size(px(theme::CAPTION))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if targeted {
                accent
            } else {
                theme::text_secondary()
            })
            .when(targeted, |d| d.bg(theme::selected_bg()))
            .hover(|s| s.bg(theme::hover_bg()))
            .when(!searching, |d| {
                d.cursor_pointer()
                    .child(icons::chevron(
                        IconName::ChevronRight,
                        self.expanded(group),
                        15.,
                        theme::text_secondary(),
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let section = &mut this.groups_mut().groups[group];
                        section.collapsed = !section.collapsed;
                        this.prefs.save();
                        cx.notify();
                    }))
            })
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(26.))
                    .h(px(24.))
                    .child(
                        div()
                            .when(named, |d| {
                                d.group_hover(hover_id.clone(), |s| s.opacity(0.))
                            })
                            .child(count.to_string()),
                    )
                    .when(named, |d| {
                        d.child(
                            div()
                                .id(("edit-sidebar-group", group))
                                .icon_button("Edit group")
                                .absolute()
                                .inset_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_md()
                                .cursor_pointer()
                                .opacity(0.)
                                .group_hover(hover_id, |s| s.opacity(1.))
                                .hover(|s| s.bg(theme::hover_strong()))
                                .child(icons::icon(IconName::Dots, 16., theme::text_primary()))
                                .on_click(cx.listener(
                                    move |this, event: &gpui::ClickEvent, window, cx| {
                                        cx.stop_propagation();
                                        this.open_group_editor(&edit, event.position(), window, cx);
                                    },
                                )),
                        )
                    }),
            )
            .when(named, |d| {
                d.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_group_editor(&menu_name, event.position, window, cx);
                    }),
                )
            });
        header
            .when(named && !searching, |d| {
                d.on_drag(Moving::Group(name.clone()), self.start_drag(name, None, cx))
            })
            .into_any_element()
    }

    pub(super) fn start_drag(
        &self,
        name: String,
        avatar: Option<(BlobShape, Hsla)>,
        cx: &Context<Self>,
    ) -> impl Fn(&Moving, Point<Pixels>, &mut Window, &mut App) -> Entity<Preview> + 'static {
        let start = cx.listener(|this, moving: &Moving, _, cx| {
            this.hovered_pinned_bot_id = None;
            this.sidebar_drag = Some(DragSession {
                item: moving.clone(),
                waiting: None,
                expanded: Vec::new(),
                last_frame: Instant::now(),
            });
            this.bot_menu = None;
            cx.notify();
        });
        move |moving, offset, window, cx| {
            start(moving, window, cx);
            cx.new(|_| Preview {
                offset,
                name: name.clone(),
                avatar,
            })
        }
    }

    fn bot_row(&self, index: usize, cx: &Context<Self>) -> gpui::AnyElement {
        let bot = &self.bots[index];
        let menu_id = bot.id.clone();
        let bot_id = bot.id.clone();
        let pin_id = bot.id.clone();
        let shape = BlobShape::from_bot(bot.avatar_shape.as_deref(), &bot.id, index);
        let color = theme::bot_accent_for_index(index, bot.accent_color.as_deref());
        bot_list_row(
            bot.id.clone(),
            bot.label(),
            self.bot_preview(bot),
            shape,
            color,
            self.selected_bot_id.as_ref() == Some(&bot.id),
            self.prefs.pinned_bot_ids.contains(&bot.id),
            self.routines.unread_for_bot(&bot.id),
            cx.listener(move |this, event, _, cx| this.show_bot_menu(menu_id.clone(), event, cx)),
            cx.listener(move |this, _, _, cx| this.bot_action(bot_id.clone(), BotAction::Open, cx)),
            cx.listener(move |this, _, _, cx| this.toggle_pin_bot(pin_id.clone(), cx)),
        )
        .on_drag(
            Moving::Bot(bot.id.clone()),
            self.start_drag(bot.label(), Some((shape, color)), cx),
        )
        .into_any_element()
    }

    fn rows(&self, query: &str) -> Vec<Row> {
        let indices: HashMap<_, _> = self
            .bots
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id.as_str(), i))
            .collect();
        // Filter only the tiles actually shown.
        // Keep original slots for drag insertion and include pins in searches.
        let tiles = self.pinned_bots_list();
        let mut rows = Vec::new();
        for (group, section) in self.groups().groups.iter().enumerate() {
            let all = query.is_empty() || section.name.to_lowercase().contains(query);
            let start = rows.len();
            rows.push(Row {
                group,
                entry: Entry::Header(0),
            });
            let mut count = 0;
            for (slot, id) in section.bots.iter().enumerate() {
                let Some(&index) = indices.get(id.as_str()) else {
                    continue;
                };
                if query.is_empty() && tiles.iter().any(|(tile, _)| *tile == index) {
                    continue;
                }
                let bot = &self.bots[index];
                if !all
                    && !bot.name.to_lowercase().contains(query)
                    && !bot.instructions.to_lowercase().contains(query)
                {
                    continue;
                }
                count += 1;
                if !query.is_empty() || self.expanded(group) || self.groups().groups.len() == 1 {
                    rows.push(Row {
                        group,
                        entry: Entry::Bot { slot, index },
                    });
                }
            }
            if count == 0 && ((!query.is_empty() && !all)
                || (query.is_empty() && !tiles.is_empty() && self.groups().groups.len() == 1
                    && self.sidebar_drag.is_none())) {
                rows.pop();
            } else {
                rows[start].entry = Entry::Header(count);
            }
        }
        rows
    }

    pub(super) fn render_groups(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        if !cx.has_active_drag() {
            self.sidebar_drag = None;
        }
        let rows = self.rows(query);
        let scroll = &self.sidebar_scroll;
        if let Some(drag) = &mut self.sidebar_drag {
            if cx.active_drag_cursor_style() != Some(CursorStyle::ClosedHand) {
                cx.set_active_drag_cursor_style(CursorStyle::ClosedHand, window);
            }
            let now = Instant::now();
            scroll_edges(scroll, window, now.duration_since(drag.last_frame));
            drag.last_frame = now;
        }
        let target = self
            .sidebar_drag
            .as_ref()
            .and_then(|d| target_at(scroll, &rows, &d.item, window.mouse_position()));
        let pending = target
            .filter(|t| query.is_empty() && !self.expanded(t.group))
            .map(|t| t.group);
        if let Some(drag) = &mut self.sidebar_drag
            && matches!(drag.item, Moving::Bot(_))
        {
            drag.peek(pending, window);
        }
        let moving = self.sidebar_drag.as_ref().map(|d| &d.item);
        let accent = self.effective_accent();
        let list = div()
            .id("bot-list-scroll")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(scroll)
            .px(px(8.))
            .pt(px(4.))
            .pb(px(28.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(rows.iter().enumerate().map(|(i, row)| {
                let section = &self.groups().groups[row.group];
                let dim = match moving {
                    Some(Moving::Group(name)) => name == &section.name,
                    Some(Moving::Bot(id)) => {
                        matches!(row.entry, Entry::Bot { index, .. } if id == &self.bots[index].id)
                    }
                    None => false,
                };
                let targeted = target.is_some_and(|t| t.group == row.group)
                    && matches!(moving, Some(Moving::Bot(_)));
                let content = match row.entry {
                    Entry::Header(count) => {
                        self.header(row.group, count, !query.is_empty(), targeted, cx)
                    }
                    Entry::Bot { index, .. } => {
                        let bot = self.bot_row(index, cx);
                        crate::motion::reveal(
                            format!("sidebar-bot-{}", self.bots[index].id),
                            div().child(bot),
                        )
                        .into_any_element()
                    }
                };
                div()
                    .relative()
                    .flex_shrink_0()
                    .w_full()
                    .child(div().when(dim, |d| d.opacity(0.35)).child(content))
                    .when(target.is_some_and(|t| t.line == i), |d| {
                        d.child(marker(false, accent))
                    })
                    .when(
                        i + 1 == rows.len() && target.is_some_and(|t| t.line == rows.len()),
                        |d| d.child(marker(true, accent)),
                    )
            }))
            .when(
                (rows.is_empty() && !query.is_empty()) || self.bots.is_empty() && self.groups().groups.len() == 1,
                |el| {
                    el.child(
                        div()
                            .px(px(12.))
                            .py(px(10.))
                            .text_size(px(12.5))
                            .text_color(theme::text_muted())
                            .child(if self.bots.is_empty() {
                                "No bots yet. Click + to create one."
                            } else {
                                "No matching bots."
                            }),
                    )
                },
            );
        list.on_drop(cx.listener(move |this, item: &Moving, window, cx| {
            this.sidebar_drag = None;
            let Some(t) = target_at(&this.sidebar_scroll, &rows, item, window.mouse_position())
            else {
                return;
            };
            let layout = this.groups_mut();
            let Some(group) = layout.groups.get(t.group) else {
                return;
            };
            match item {
                Moving::Group(name) => layout.move_group(name, t.group),
                Moving::Bot(id) => layout.move_bot(id, &group.name.clone(), t.slot),
            }
            this.prefs.save();
            cx.notify();
        }))
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: f32, group: bool) -> Target {
        let rows = [
            Row {
                group: 0,
                entry: Entry::Header(2),
            },
            Row {
                group: 0,
                entry: Entry::Bot { slot: 0, index: 0 },
            },
            Row {
                group: 0,
                entry: Entry::Bot { slot: 4, index: 1 },
            },
            Row {
                group: 1,
                entry: Entry::Header(0),
            },
            Row {
                group: 2,
                entry: Entry::Header(0),
            },
        ];
        destination(&rows, group, px(y), |i| {
            let (top, height) = [(0., 32.), (36., 54.), (94., 54.), (152., 32.), (188., 32.)][i];
            Some(Bounds::new(
                point(px(0.), px(top)),
                gpui::size(px(200.), px(height)),
            ))
        })
        .unwrap()
    }

    #[test]
    fn exact_row_halves_gaps_and_empty_sections() {
        assert_eq!(
            at(20., false),
            Target {
                group: 0,
                slot: 0,
                line: 1
            }
        );
        assert_eq!(at(62., false), at(20., false));
        assert_eq!(
            at(63., false),
            Target {
                group: 0,
                slot: 1,
                line: 2
            }
        );
        assert_eq!(at(91., false), at(63., false));
        // Filtered-out IDs keep their original slots.
        assert_eq!(
            at(95., false),
            Target {
                group: 0,
                slot: 4,
                line: 2
            }
        );
        assert_eq!(
            at(147., false),
            Target {
                group: 0,
                slot: 5,
                line: 3
            }
        );
        assert_eq!(
            at(155., false),
            Target {
                group: 1,
                slot: 0,
                line: 4
            }
        );
        assert_eq!(
            at(450., false),
            Target {
                group: 2,
                slot: 0,
                line: 5
            }
        );
    }

    #[test]
    fn group_boundaries_use_headers_and_keep_ungrouped_last() {
        assert_eq!(at(10., true).line, 0);
        assert_eq!(at(18., true).line, 3);
        assert_eq!(at(160., true).group, 1);
        assert_eq!(at(175., true).group, 2);
        assert_eq!(at(450., true).line, 4);
    }
}
