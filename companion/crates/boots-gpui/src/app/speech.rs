//! Reading a message aloud.

use super::*;

impl BootsApp {
    pub(super) fn stop_speaking(&mut self) {
        if let Some((_, mut child)) = self.speech_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    pub(super) fn toggle_speak_message(&mut self, idx: usize, text: &str, cx: &mut Context<Self>) {
        self.more_menu_idx = None;
        if let Some((active_idx, mut child)) = self.speech_child.take() {
            let still_running = child.try_wait().ok().flatten().is_none();
            let _ = child.kill();
            let _ = child.wait();
            if active_idx == idx && still_running {
                self.show_toast("Stopped reading", cx);
                cx.notify();
                return;
            }
        }
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        match std::process::Command::new("/usr/bin/say")
            .arg(trimmed)
            .spawn()
        {
            Ok(child) => {
                self.speech_child = Some((idx, child));
                self.show_toast("Reading aloud…", cx);
            }
            Err(e) => {
                self.show_error(format!("Speech unavailable: {e}"), cx);
            }
        }
        cx.notify();
    }
}
