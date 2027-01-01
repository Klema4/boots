//! The left panel: search, pinned bots, groups and the profile footer.

use super::*;

fn tile_width(sidebar: f32) -> f32 {
    ((sidebar - 24.) / 3.).floor().min(100.)
}

impl BootsApp {
    pub(super) fn render_sidebar(
        &mut self,
        panes: &PaneWidths,
        shown: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tile_width = tile_width(panes.sidebar);
        let search_open = self.search_open;
        let search_field = self.search_field.clone();
        let query = search_field.read(cx).text().trim().to_lowercase();
        let bot_list = self.render_groups(&query, window, cx);
        let pinned_bots = self.pinned_bots_list();
        div()
            .relative()
            .w(px(panes.sidebar))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme::sidebar_bg())
            .child(sidebar_top_bar(
                search_open,
                cx.listener(|this, _, window, cx| {
                    this.search_open = !this.search_open;
                    if this.search_open {
                        let focus = this.search_field.read(cx).focus_handle(cx);
                        window.focus(&focus, cx);
                    } else {
                        this.search_field.update(cx, |f, cx| f.clear(cx));
                    }
                    cx.notify();
                }),
                cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
                    this.open_group_editor("", event.position(), window, cx);
                }),
                cx.listener(|this, _, window, cx| {
                    this.open_create_bot_modal(window, cx);
                }),
            ).relative().left(px(panes.sidebar + 1. - panes.left_space)).opacity(shown))
            .when(search_open, |col| {
                col.child(sidebar_search_input(
                    search_field,
                    cx.listener(|this, _, _, cx| {
                        this.search_field.update(cx, |f, cx| f.clear(cx));
                        this.search_open = false;
                        cx.notify();
                    }),
                ))
            })
            .when(!pinned_bots.is_empty() && query.is_empty(), |col| {
                col.child(
                    div()
                        .px(px(8.))
                        .py(px(8.))
                        .flex_shrink_0()
                        .flex()
                        .flex_row()
                        .items_start()
                        .justify_start()
                        .gap(px(4.))
                        .children(pinned_bots.iter().map(|(orig_idx, bot)| {
                            let menu_id = bot.id.clone();
                            let bot_id = bot.id.clone();
                            let hover_id = bot.id.clone();
                            let name = bot.label();
                            let shape = BlobShape::from_bot(
                                bot.avatar_shape.as_deref(),
                                &bot.id,
                                *orig_idx,
                            );
                            let color =
                                theme::bot_accent_for_index(*orig_idx, bot.accent_color.as_deref());
                            let show_dot = self.unread_bots.contains(&bot.id)
                                || self.routines.unread_for_bot(&bot.id);
                            pinned_bot_tile(
                                bot_id.clone(),
                                name,
                                tile_width,
                                shape,
                                color,
                                show_dot,
                                cx.listener(move |this, event, _, cx| {
                                    this.show_bot_menu(menu_id.clone(), event, cx);
                                }),
                                cx.listener(move |this, _, _, cx| {
                                    this.bot_action(bot_id.clone(), BotAction::Open, cx);
                                }),
                                cx.listener(move |this, is_hovered: &bool, _, cx| {
                                    if *is_hovered {
                                        this.hovered_pinned_bot_id = Some(hover_id.clone());
                                    } else if this.hovered_pinned_bot_id.as_deref()
                                        == Some(hover_id.as_str())
                                    {
                                        this.hovered_pinned_bot_id = None;
                                    }
                                    cx.notify();
                                }),
                            ).when(self.selected_bot_id.as_ref() == Some(&bot.id), |tile| {
                                tile.bg(theme::selected_bg())
                            }).on_drag(
                                groups::Moving::Bot(bot.id.clone()),
                                self.start_drag(bot.label(), Some((shape, color)), cx),
                            )
                        })),
                )
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .child(bot_list)
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .child(fade_bottom(theme::sidebar_bg(), 34.)),
                    ),
            )
            .child(profile_footer(
                self.members
                    .iter()
                    .find(|member| member.me)
                    .map(|member| member.avatar.trim())
                    .filter(|avatar| !avatar.is_empty())
                    .map(str::to_owned),
                self.prefs.user_initials(),
                self.prefs.display_name.clone(),
                self.profile_menu_open,
                cx.listener(|this, _, _, cx| {
                    this.profile_menu_open = !this.profile_menu_open;
                    this.composer_plus_open = false;
                    this.composer_prompts_open = false;
                    cx.notify();
                }),
                cx.listener(|this, _, window, cx| {
                    this.open_connectors(window, cx);
                }),
            ))
            .into_any_element()
    }

    /// The last reply of the pinned bot under the pointer.
    pub(super) fn render_pinned_preview(&self, sidebar: f32) -> Option<AnyElement> {
        let hovered = self.hovered_pinned_bot_id.as_deref()?;
        let (idx, bot) = self.bots.iter().enumerate().find(|(_, bot)| bot.id == hovered)?;
        let right = self
            .pinned_bots_list()
            .iter()
            .position(|(_, bot)| bot.id == hovered)
            .map_or(sidebar, |i| 8. + (i + 1) as f32 * (tile_width(sidebar) + 4.));
        let search = if self.search_open { 42. } else { 0. };
        Some(
            pinned_hover_popover(
                bot.name.clone(),
                BlobShape::from_bot(bot.avatar_shape.as_deref(), &bot.id, idx),
                theme::bot_accent_for_index(idx, bot.accent_color.as_deref()),
                self.bot_preview(bot),
                right + 4.,
                theme::TOOLBAR_HEIGHT + 14. + search,
            )
            .into_any_element(),
        )
    }
}
