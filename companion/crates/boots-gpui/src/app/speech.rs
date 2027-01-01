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
        match speak(trimmed.to_owned())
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

/// Starts the voice of the system. The text goes through stdin, because a reply
/// that begins with a dash would otherwise be read as an option.
fn speak(text: String) -> anyhow::Result<std::process::Child> {
    use std::{io::Write as _, process::Stdio};
    let mut child = voice()?.stdin(Stdio::piped()).stdout(Stdio::null()).spawn()?;
    let mut input = child.stdin.take().context("no input")?;
    // A long text does not fit into the pipe at once.
    std::thread::spawn(move || {
        let _ = input.write_all(text.as_bytes());
    });
    Ok(child)
}

#[cfg(target_os = "macos")]
fn voice() -> anyhow::Result<std::process::Command> {
    Ok(std::process::Command::new("/usr/bin/say"))
}

#[cfg(windows)]
fn voice() -> anyhow::Result<std::process::Command> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = std::process::Command::new("powershell.exe");
    command.creation_flags(CREATE_NO_WINDOW).args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "Add-Type -AssemblyName System.Speech; \
         [Console]::InputEncoding = New-Object Text.UTF8Encoding $false; \
         (New-Object Speech.Synthesis.SpeechSynthesizer).Speak([Console]::In.ReadToEnd())",
    ]);
    Ok(command)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn voice() -> anyhow::Result<std::process::Command> {
    let program = ["espeak-ng", "espeak"]
        .into_iter()
        .find_map(|name| which::which(name).ok())
        .context("install espeak-ng first")?;
    let mut command = std::process::Command::new(program);
    command.arg("--stdin");
    Ok(command)
}
