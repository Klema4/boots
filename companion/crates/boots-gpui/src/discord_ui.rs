//! Chatting with bots on Discord, in the details of the Discord connector.

use boots_client::SaveDiscord;
use gpui::{Context, Hsla, IntoElement, ParentElement, Styled, div, px};

use crate::app::BootsApp;
use crate::connectors_ui::open_url_in_browser;
use crate::runtime;
use crate::theme;
use crate::widgets::{compact_button, toggle_switch};

impl BootsApp {
    pub(crate) fn fetch_discord(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            // Servers without this feature have no such address.
            let Ok(found) = runtime::run(async move { client.discord().await }).await else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.discord = found;
                cx.notify();
            });
        })
        .detach();
    }

    fn save_discord(&mut self, change: SaveDiscord, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else {
            return;
        };
        if self.discord_saving {
            return;
        }
        self.discord_saving = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move { client.save_discord(&change).await }).await;
            let _ = this.update(cx, |app, cx| {
                app.discord_saving = false;
                match result {
                    Ok(saved) => app.discord = Some(saved),
                    Err(e) => app.show_error(format!("{e}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_discord(&self, accent: Hsla, cx: &Context<Self>) -> Option<gpui::Div> {
        let discord = self.discord.as_ref()?;
        let (enabled, routines) = (discord.enabled, discord.routines);
        let status = if self.discord_saving {
            "Saving…".to_owned()
        } else if !enabled {
            "Write to your bots in private messages, by mentioning them or with /ask.".to_owned()
        } else if let Some(problem) = &discord.problem {
            problem.clone()
        } else if discord.online {
            let name = discord.user_name.as_deref().unwrap_or("you");
            format!("Connected. Bots answer only {name}.")
        } else {
            "Connecting…".to_owned()
        };
        let row = |label: &'static str, switch: gpui::AnyElement| {
            div().flex().items_center().justify_between().text_size(px(13.)).child(label).child(switch)
        };
        let link = |id: &'static str, label: &'static str, url: Option<String>| {
            url.map(|url| {
                compact_button(id, label, None, true, cx.listener(move |app, _, _, cx| {
                    if let Err(e) = open_url_in_browser(&url) {
                        app.show_error(format!("Could not open the browser: {e}"), cx);
                    }
                }))
            })
        };
        let small = || div().text_size(px(13.)).text_color(theme::text_secondary());
        let chat = toggle_switch("discord-chat", "Chat in Discord", enabled, accent, cx.listener(move |app, _, _, cx| {
            app.save_discord(SaveDiscord { enabled: Some(!enabled), ..Default::default() }, cx)
        }));
        let results = toggle_switch("discord-routines", "Routine results in Discord", routines, accent, cx.listener(move |app, _, _, cx| {
            app.save_discord(SaveDiscord { routines: Some(!routines), ..Default::default() }, cx)
        }));
        let section = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(row("Chat with bots on Discord", chat.into_any_element()))
            .child(small().child(status));
        if !enabled {
            return Some(section);
        }
        let bots = self.bots.iter().map(|bot| {
            let id = bot.id.clone();
            let chosen = discord.bot_id.as_ref() == Some(&bot.id);
            compact_button(
                format!("discord-bot-{}", bot.id),
                bot.name.clone(),
                chosen.then_some(accent),
                true,
                cx.listener(move |app, _, _, cx| {
                    app.save_discord(SaveDiscord { bot_id: Some(id.clone()), ..Default::default() }, cx)
                }),
            )
        });
        Some(
            section
                .child(row("Send routine results", results.into_any_element()))
                .child(small().child("Who answers"))
                .child(div().flex().flex_wrap().gap(px(6.)).children(bots))
                .child(small().child(
                    "Add the app to a server to write to it there. Add it to your account to use its commands anywhere.",
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .children(link("discord-server", "Add to a server", discord.server_url.clone()))
                        .children(link("discord-account", "Add to my account", discord.account_url.clone())),
                ),
        )
    }
}
