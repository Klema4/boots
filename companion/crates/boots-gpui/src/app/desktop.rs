//! The live screen of a bot's computer, with mouse and keyboard.

use crate::a11y::Control;
use super::*;
use crate::icons::{IconName as Icon, icon};
use gpui::{Pixels, Point, RenderImage, rgb};
use serde_json::{Value, json};

#[derive(Default)]
pub(super) struct Viewer {
    id: String,
    bot: String,
    image: Option<Arc<RenderImage>>,
    error: Option<String>,
    control: bool,
    busy: bool,
    pending: Option<&'static str>,
    events: Vec<Value>,
    scroll: f32,
}

impl Viewer {
    fn push(&mut self, event: Value) {
        if !self.control {
            return;
        }
        // Retain every transition, but only the last position in a run of moves.
        if event["button"] == 0 && self.events.last().is_some_and(|e| e["button"] == 0) {
            self.events.pop();
        }
        if self.events.len() == 64 {
            self.release();
        } else {
            self.events.push(event);
        }
    }

    fn release(&mut self) {
        if self.control || self.pending == Some("take") {
            self.control = false;
            self.pending = Some("release");
            self.events.clear();
            self.scroll = 0.;
        }
    }
}

#[derive(Clone, Copy)]
struct Surface {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}
impl Surface {
    fn fit(w: f32, h: f32) -> Self {
        let width = (w - 32.).min((h - 120.) * 1.6).max(1.);
        let height = width / 1.6;
        Self {
            x: (w - width) / 2.,
            y: (h - height) / 2. - 6.,
            width,
            height,
        }
    }
    fn pointer(self, p: Point<Pixels>, button: u8, down: bool) -> Value {
        let x = (((f32::from(p.x) - self.x) / self.width) * 1152.).clamp(0., 1151.) as u16;
        let y = (((f32::from(p.y) - self.y) / self.height) * 720.).clamp(0., 719.) as u16;
        json!({"type":"pointer","x":x,"y":y,"button":button,"down":down})
    }
}

impl BootsApp {
    pub(super) fn close_desktop(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = self.desktop.take() {
            if let Some(image) = view.image {
                cx.drop_image(image, None)
            }
            cx.notify();
        }
    }
    pub(super) fn release_desktop(&mut self) {
        if let Some(view) = &mut self.desktop {
            view.release()
        }
    }
    pub(super) fn open_desktop(
        &mut self,
        generation: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bot) = self.private_bot() else {
            return;
        };
        let Ok(client) = self.client() else { return };
        self.prepare_modal();
        let viewer = boots_client::runners::viewer_id();
        self.desktop = Some(Viewer {
            id: viewer.clone(),
            bot: bot.clone(),
            ..Default::default()
        });
        window.focus(&self.settings_focus, cx);
        cx.notify();
        let renderer = cx.svg_renderer();
        cx.spawn(async move|this,cx|{
            let mut after=0;
            loop {
                let request=this.update(cx,|app,cx|{
                    let private=app.private_bot();
                    let view=app.desktop.as_mut().filter(|v|v.id==viewer)?;
                    if private.as_ref()!=Some(&view.bot) {
                        app.close_desktop(cx);
                        return None;
                    }
                    let mode=view.pending.unwrap_or(if view.control {"control"}else{"watch"});
                    Some(json!({"viewer":viewer,"mode":mode,"generation":generation,"after":after,
                        "events":std::mem::take(&mut view.events)}))
                }).ok().flatten();
                let Some(body)=request else{break};
                let mode=body["mode"].as_str().unwrap().to_owned();
                let (api,id,renderer)=(client.clone(),bot.clone(),renderer.clone());
                let response=runtime::run(async move{
                    let reply=api.computer_desktop(&id,&body).await?;
                    let image=match reply["frame"].as_str(){
                        Some(s)=>{
                            anyhow::ensure!(s.len()<=61440,"Frame too large");
                            let data=BASE64.decode(s)?;
                            anyhow::ensure!(data.get(158..168)==Some(&b"\xff\xc0\0\x11\x08\x02\xd0\x04\x80\x03"[..]),"Unexpected desktop format");
                            Some(Image::from_bytes(ImageFormat::Jpeg,data).to_image_data(renderer)?)
                        },
                        None=>None
                    };
                    Ok((reply,image))
                }).await;
                let keep=this.update(cx,|app,cx|{
                    let Some(view)=app.desktop.as_mut().filter(|v|v.id==viewer) else{return false};
                    if view.pending==Some(mode.as_str()) {view.pending=None}
                    match response {
                        Ok((reply,image))=>{
                            if mode=="take" && reply["retry_take"]==true && view.pending.is_none(){
                                view.pending=Some("take");
                            }
                            after=reply["seq"].as_u64().unwrap_or(0);
                            let control=reply["control"]==true && view.pending!=Some("release");
                            let busy=reply["busy"]==true;
                            if view.control!=control || view.busy!=busy || image.is_some() || matches!(mode.as_str(),"take"|"release") {
                                cx.notify();
                            }
                            view.control=control;
                            view.busy=busy;
                            if !control {view.events.clear()}
                            if let Some(image)=image && let Some(old)=view.image.replace(image) {
                                cx.drop_image(old,None);
                            }
                            true
                        },
                        Err(e)=>{
                            view.control=false;
                            view.pending=None;
                            view.events.clear();
                            view.error=Some(e.to_string());
                            if let Some(old)=view.image.take(){cx.drop_image(old,None)}
                            cx.notify();
                            false
                        }
                    }
                }).unwrap_or(false);
                if !keep {break}
                cx.background_executor().timer(Duration::from_millis(55)).await;
            }
            // Also covers switching bots and closing the window. Server lease handles client loss.
            let _=runtime::run(async move{
                client.computer_desktop(&bot,&json!({"viewer":viewer,"mode":"close","generation":generation,"after":after})).await
            }).await;
        }).detach();
    }

    fn desktop_key(
        &mut self,
        key: &str,
        ctrl: bool,
        shift: bool,
        alt: bool,
        cx: &mut Context<Self>,
    ) {
        if key == "escape" {
            if self
                .desktop
                .as_ref()
                .is_some_and(|v| v.control || v.pending == Some("take"))
            {
                self.release_desktop();
                cx.notify();
            } else {
                self.close_desktop(cx);
            }
            return;
        }
        if (key.chars().count() == 1 && !key.contains(char::is_control))
            || matches!(
                key,
                "enter"
                    | "space"
                    | "tab"
                    | "backspace"
                    | "delete"
                    | "up"
                    | "down"
                    | "left"
                    | "right"
                    | "home"
                    | "end"
                    | "pageup"
                    | "pagedown"
                    | "f1"
                    | "f2"
                    | "f3"
                    | "f4"
                    | "f5"
                    | "f6"
                    | "f7"
                    | "f8"
                    | "f9"
                    | "f10"
                    | "f11"
                    | "f12"
            )
        {
            if let Some(v) = &mut self.desktop {
                v.push(json!({"type":"key","key":key,"ctrl":ctrl,"shift":shift,"alt":alt}))
            }
        }
    }

    pub(super) fn render_desktop(
        &self,
        window: &mut Window,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let view = self.desktop.as_ref().unwrap();
        let size = super::content_size(window);
        let caption = window.viewport_size().height - size.height;
        let surface = Surface::fit(size.width.into(), size.height.into());
        let mut screen = div()
            .absolute()
            .left(px(surface.x))
            .top(px(surface.y))
            .w(px(surface.width))
            .h(px(surface.height))
            .rounded(px(11.))
            .overflow_hidden()
            .bg(theme::surface_recessed())
            .flex()
            .items_center()
            .justify_center()
            .text_color(theme::text_secondary());
        if let Some(image) = &view.image {
            screen = screen.child(gpui::img(image.clone()).size_full());
        } else if let Some(error) = &view.error {
            screen = screen.child(crate::widgets::error_notice(error.clone()).max_w(px(480.)));
        } else {
            screen = screen.child("Starting desktop…");
        }
        if view.control {
            let surface = Surface { y: surface.y + caption.as_f32(), ..surface };
            for (mouse, button) in [
                (MouseButton::Left, 1),
                (MouseButton::Middle, 2),
                (MouseButton::Right, 3),
            ] {
                screen = screen
                    .on_mouse_down(
                        mouse,
                        cx.listener(move |app, e: &gpui::MouseDownEvent, _, _| {
                            if let Some(v) = &mut app.desktop {
                                v.push(surface.pointer(e.position, button, true))
                            }
                        }),
                    )
                    .on_mouse_up(
                        mouse,
                        cx.listener(move |app, e: &MouseUpEvent, _, _| {
                            if let Some(v) = &mut app.desktop {
                                v.push(surface.pointer(e.position, button, false))
                            }
                        }),
                    )
                    .on_mouse_up_out(
                        mouse,
                        cx.listener(|app, _, _, _| {
                            if let Some(v) = &mut app.desktop {
                                v.push(json!({"type":"reset"}))
                            }
                        }),
                    );
            }
            screen = screen
                .on_mouse_move(cx.listener(move |app, e: &MouseMoveEvent, _, _| {
                    if let Some(v) = &mut app.desktop {
                        v.push(surface.pointer(e.position, 0, false))
                    }
                }))
                .on_scroll(cx.listener(move |app, e: &gpui::ScrollEvent, _, _| {
                    if let Some(v) = &mut app.desktop {
                        v.scroll = (v.scroll + f32::from(e.delta.pixel_delta(px(36.)).y))
                            .clamp(-180., 180.);
                        while v.scroll.abs() >= 36. {
                            v.push(surface.pointer(
                                e.position,
                                if v.scroll > 0. { 4 } else { 5 },
                                true,
                            ));
                            v.scroll -= 36. * v.scroll.signum();
                        }
                    }
                }));
        }
        let button = |id: &'static str, symbol| {
            div()
                .id(id)
                .size(px(32.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(theme::elevated()))
                .child(icon(symbol, 18., theme::control_icon()))
        };
        let ready = view.image.is_some() && !view.busy && view.pending.is_none();
        let toolbar = div()
            .flex()
            .items_center()
            .gap(px(9.))
            .bg(theme::surface_card())
            .rounded_full()
            .p(px(5.))
            .pl(px(16.))
            .child(icon(
                if view.control { Icon::Mouse } else { Icon::Eye },
                17.,
                theme::text_secondary(),
            ))
            .child(if view.control {
                "You’re in control"
            } else if view.busy {
                "In use elsewhere"
            } else {
                "Watching"
            })
            .child(
                div()
                    .ml(px(6.))
                    .id("take-control")
                    .readable(gpui::Role::Button, if view.control { "Release control" } else { "Take control" })
                    .rounded_full()
                    .px(px(15.))
                    .h(px(34.))
                    .flex()
                    .items_center()
                    .text_color(if ready {
                        theme::app_bg()
                    } else {
                        theme::text_muted()
                    })
                    .bg(if ready {
                        theme::text_primary()
                    } else {
                        theme::elevated()
                    })
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(ready, |el| {
                        el.button(if view.control { "Release control" } else { "Take control" }).cursor_pointer()
                            .hover(|s| s.bg(rgb(0xdddddf)))
                            .on_click(cx.listener(|app, _, _, cx| {
                                if let Some(v) = &mut app.desktop {
                                    if v.control {
                                        v.release()
                                    } else {
                                        v.pending = Some("take")
                                    }
                                    cx.notify();
                                }
                            }))
                    })
                    .child(if view.control {
                        "Release control"
                    } else {
                        "Take control"
                    }),
            );
        div()
            .id("live-desktop")
            .relative()
            .size_full()
            .track_focus(&self.settings_focus)
            .bg(theme::app_bg())
            .text_color(theme::text_primary())
            .font_family("Instrument Sans")
            .text_size(px(14.))
            .on_action(cx.listener(|app, _: &CancelOverlay, _, cx| {
                app.desktop_key("escape", false, false, false, cx)
            }))
            .on_action(cx.listener(|app, _: &FormTab, _, cx| {
                app.desktop_key("tab", false, false, false, cx)
            }))
            .on_action(cx.listener(|app, _: &FormTabPrev, _, cx| {
                app.desktop_key("tab", false, true, false, cx)
            }))
            // Shortcuts of the app belong to the other computer here.
            .on_action(cx.listener(|app, _: &ToggleSidebar, _, cx| app.desktop_key("b", true, false, false, cx)))
            .on_action(cx.listener(|app, _: &NewChat, _, cx| app.desktop_key("n", true, false, false, cx)))
            .on_action(cx.listener(|app, _: &OpenSettings, _, cx| app.desktop_key(",", true, false, false, cx)))
            .on_action(cx.listener(|app, _: &FindBot, _, cx| app.desktop_key("f", true, false, false, cx)))
            .on_key_down(cx.listener(|app, e: &gpui::KeyDownEvent, window, cx| {
                let k = &e.keystroke;
                let m = k.modifiers;
                let typed = k
                    .key_char
                    .as_deref()
                    .filter(|s| !s.contains(char::is_control) && !m.control && !m.platform);
                app.desktop_key(
                    typed.unwrap_or(&k.key),
                    m.control || m.platform,
                    m.shift && typed.is_none(),
                    m.alt && typed.is_none(),
                    cx,
                );
                window.prevent_default();
                cx.stop_propagation();
            }))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .w_full()
                    .h(px(54.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .child(icon(Icon::DeviceDesktop, 17., theme::text_secondary()))
                    .child(
                        div()
                            .max_w(px(280.))
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(self.selected_bot_name()),
                    )
                    .child(
                        div()
                            .absolute()
                            .right(px(16.))
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .child(
                                button(
                                    "desktop-expand",
                                    if window.is_fullscreen() {
                                        Icon::Minimize
                                    } else {
                                        Icon::Maximize
                                    },
                                )
                                .on_click(
                                    cx.listener(|_, _, window, _| window.toggle_fullscreen()),
                                ),
                            )
                            .child(
                                button("desktop-close", Icon::X)
                                    .on_click(cx.listener(|app, _, _, cx| app.close_desktop(cx))),
                            ),
                    ),
            )
            .child(screen)
            .child(
                div()
                    .absolute()
                    .bottom(px(11.))
                    .w_full()
                    .flex()
                    .justify_center()
                    .when(view.error.is_none(), |e| e.child(toolbar))
                    .when(view.error.is_some(), |e| {
                        e.child(compact_button(
                            "desktop-back",
                            "Back to chat",
                            None,
                            true,
                            cx.listener(|app, _, _, cx| app.close_desktop(cx)),
                        ))
                    }),
            )
    }
}

#[test]
fn desktop_scales_and_clamps_pointer() {
    for (w, h) in [(900., 620.), (1600., 800.)] {
        let s = Surface::fit(w, h);
        let p = s.pointer(point(px(w / 2.), px(h / 2. - 6.)), 1, true);
        assert_eq!(p["x"], 576);
        assert_eq!(p["y"], 360);
        assert_eq!(s.pointer(point(px(w), px(h)), 1, false)["y"], 719);
    }
}
