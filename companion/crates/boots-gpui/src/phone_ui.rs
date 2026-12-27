//! Pairing a phone with a QR code.

use crate::{
    app::BootsApp,
    runtime, theme,
    widgets::{compact_button, panel, settings_group_title},
};
use gpui::{Bounds, Context, Hsla, canvas, div, fill, point, prelude::*, px, rgb, size};
use qrcode::{Color, EcLevel, QrCode};
use std::time::{Duration, Instant};

const CODE_LIFETIME: Duration = Duration::from_secs(15 * 60);

pub(crate) enum PhonePairing {
    Preparing,
    /// Only this computer can reach the server.
    LocalOnly,
    Ready {
        server: String,
        code: String,
        modules: Vec<bool>,
        width: usize,
        created: Instant,
    },
}

fn pairing_link(server: &str, code: &str) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("server", server)
        .append_pair("code", code)
        .finish();
    format!("boots://pair?{query}")
}

impl PhonePairing {
    fn ready(server: String, code: String) -> anyhow::Result<Self> {
        let qr = QrCode::with_error_correction_level(pairing_link(&server, &code), EcLevel::M)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(Self::Ready {
            width: qr.width(),
            modules: qr.to_colors().into_iter().map(|c| c == Color::Dark).collect(),
            server,
            code,
            created: Instant::now(),
        })
    }
}

impl BootsApp {
    fn connect_phone(&mut self, cx: &mut Context<Self>) {
        let Ok(client) = self.client() else { return };
        let account = self.creds.as_ref().map(|c| c.paired_at.clone());
        self.phone = Some(PhonePairing::Preparing);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = runtime::run(async move {
                match client.phone_address().await {
                    Some(server) => PhonePairing::ready(server, client.invite(true).await?),
                    None => Ok(PhonePairing::LocalOnly),
                }
            })
            .await;
            let _ = this.update(cx, |app, cx| {
                if app.creds.as_ref().map(|c| &c.paired_at) != account.as_ref() {
                    return;
                }
                match result {
                    Ok(pairing) => app.phone = Some(pairing),
                    Err(e) => {
                        app.phone = None;
                        app.show_error(format!("Couldn’t create code: {e}"), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn phone_pairing(&self, accent: Hsla, cx: &Context<Self>) -> impl IntoElement {
        let button = |label: &'static str, enabled| {
            compact_button("connect-phone", label, Some(accent), enabled,
                cx.listener(|app, _, _, cx| app.connect_phone(cx)))
        };
        let body = panel()
            .p(px(14.))
            .gap(px(12.))
            .text_size(px(13.))
            .text_color(theme::text_secondary());
        let body = match &self.phone {
            Some(PhonePairing::Preparing) => body.child(button("Preparing…", false)),
            Some(PhonePairing::LocalOnly) => body
                .child("The server only accepts connections from this computer, so a phone cannot reach it. \
                        Start it with BOOTS_LISTEN=0.0.0.0:8080 to allow your local network, or connect \
                        this app to a public https:// address.")
                .child(button("Try again", true)),
            Some(PhonePairing::Ready { server, code, modules, width, created })
                if created.elapsed() < CODE_LIFETIME =>
            {
                body.child("Scan this with the phone’s camera. It gives full access to your account, \
                            works once and expires in 15 minutes.")
                    .child(qr_code(modules.clone(), *width))
                    .child(div().text_color(theme::text_primary()).child(format!("Server: {server}")))
                    .child(div().text_color(theme::text_primary()).child(format!("Code: {code}")))
                    .child(button("New code", true))
            }
            _ => body
                .child("Use your bots from the Boots app for Android or iPhone.")
                .child(button("Connect a phone", true)),
        };
        div()
            .flex()
            .flex_col()
            .child(settings_group_title("Phone"))
            .child(body)
    }
}

fn qr_code(modules: Vec<bool>, width: usize) -> impl IntoElement {
    // Scanners need a light margin of four modules.
    const MODULE: f32 = 5.;
    let side = (width + 8) as f32 * MODULE;
    div().size(px(side)).flex_shrink_0().rounded(px(10.)).bg(rgb(0xffffff)).child(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                for (row, line) in modules.chunks(width).enumerate() {
                    let mut x = 0;
                    // Joining neighbours avoids hairlines between modules.
                    for run in line.chunk_by(|a, b| a == b) {
                        if run[0] {
                            let origin = bounds.origin
                                + point(px((x + 4) as f32 * MODULE), px((row + 4) as f32 * MODULE));
                            let area = size(px(run.len() as f32 * MODULE), px(MODULE));
                            window.paint_quad(fill(Bounds::new(origin, area), rgb(0x000000)));
                        }
                        x += run.len();
                    }
                }
            },
        )
        .size_full(),
    )
}

#[test]
fn link_is_escaped_and_fits_a_code() {
    let link = pairing_link("http://192.168.1.20:8080", "AB&C 1+2");
    assert_eq!(link, "boots://pair?server=http%3A%2F%2F192.168.1.20%3A8080&code=AB%26C+1%2B2");
    let Ok(PhonePairing::Ready { modules, width, .. }) =
        PhonePairing::ready("http://192.168.1.20:8080".into(), "ABCD-1234".into())
    else {
        panic!("no code");
    };
    assert_eq!(modules.len(), width * width);
}
