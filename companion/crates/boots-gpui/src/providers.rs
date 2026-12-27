//! Run unmodified, user-installed CLIs. No shell, credential files, arbitrary
//! executables, or provider credentials in the Boots protocol or preferences.
mod catalog;
mod local;
pub use catalog::Model;

use anyhow::{Context, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use boots_client::MessageImage;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    time::timeout,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum Provider {
    Codex,
    Claude,
    Antigravity,
    OpenCode,
    Copilot,
    Ollama,
    LmStudio,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Selection {
    pub provider: Provider,
    pub model: String,
    #[serde(default)]
    pub effort: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Checking,
    Missing,
    SignedOut,
    SigningIn,
    Ready(&'static str),
    Failed(&'static str),
}

impl Provider {
    pub const ALL: [Provider; 7] = [
        Self::Codex,
        Self::Claude,
        Self::Antigravity,
        Self::OpenCode,
        Self::Copilot,
        Self::Ollama,
        Self::LmStudio,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude Code",
            Self::Antigravity => "Antigravity",
            Self::OpenCode => "OpenCode CLI",
            Self::Copilot => "GitHub Copilot",
            Self::Ollama => "Ollama",
            Self::LmStudio => "LM Studio",
        }
    }

    pub fn install_url(self) -> &'static str {
        match self {
            Self::Codex => "https://developers.openai.com/codex/cli/",
            Self::Claude => "https://code.claude.com/docs/en/setup",
            Self::OpenCode => "https://opencode.ai/docs/cli/",
            Self::Copilot => {
                "https://docs.github.com/en/copilot/how-tos/copilot-cli/install-copilot-cli"
            }
            Self::Ollama => "https://docs.ollama.com/quickstart",
            Self::LmStudio => "https://lmstudio.ai/docs/developer/core/server",
            Self::Antigravity => "https://antigravity.google/docs/getting-started/?tab=cli",
        }
    }

    pub fn login_command(self) -> &'static str {
        match self {
            Self::Codex => "codex login",
            Self::Claude => "claude auth login",
            Self::Antigravity => "agy login",
            Self::OpenCode => "opencode auth login",
            Self::Copilot => "copilot login --web-flow",
            Self::Ollama | Self::LmStudio => "",
        }
    }

    pub fn terminal_login(self) -> String {
        #[cfg(unix)]
        if let Some(path) = self.program()
            && let Some((_, args)) = self.login_command().split_once(' ')
        {
            let path = path.to_string_lossy().replace('\'', "'\\''");
            return format!("'{path}' {args}");
        }
        self.login_command().into()
    }

    fn program(self) -> Option<PathBuf> {
        let binary = self.login_command().split_whitespace().next()?;
        // GUI applications on macOS typically get a minimal PATH from launchd.
        let mut paths: Vec<_> = env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .filter(|path| path.is_absolute())
            .collect();
        if let Some(home) = env::var_os("HOME") {
            let home = PathBuf::from(home);
            paths.extend(
                [".local/bin", ".bun/bin", ".opencode/bin", ".npm-global/bin"]
                    .map(|p| home.join(p)),
            );
        }
        #[cfg(unix)]
        paths.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
        #[cfg(target_os = "macos")]
        if let Some(home) = env::var_os("HOME") {
            let support = PathBuf::from(home).join("Library/Application Support");
            match self {
                Self::Codex => {
                    // The desktop distribution can expose a newer catalog than the
                    // standalone CLI. Use the same binary for discovery and chat.
                    paths.insert(0, "/Applications/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS".into());
                    paths.push("/Applications/Codex.app/Contents/Resources".into());
                }
                Self::Claude => {
                    // Claude Desktop rotates its bundled CLI between two fixed slots.
                    let mut slots = ["a", "b"].map(|slot| {
                        support
                            .join("Claude/claude-code-fixed")
                            .join(slot)
                            .join("claude.app/Contents/MacOS")
                    });
                    slots.sort_by_key(|dir| {
                        std::cmp::Reverse(
                            dir.join("claude")
                                .metadata()
                                .and_then(|meta| meta.modified())
                                .ok(),
                        )
                    });
                    paths.extend(slots);
                }
                Self::OpenCode | Self::Copilot | Self::Ollama | Self::LmStudio => {}
                Self::Antigravity => {
                    paths.push("/Applications/Antigravity.app/Contents/Resources/bin".into())
                }
            }
            paths.push(support.join("Boots/bin"));
        }
        which::which_in_global(binary, Some(env::join_paths(paths).ok()?))
            .ok()?
            .next()
    }

    fn command(self, dir: &Path) -> anyhow::Result<Command> {
        let path = self
            .program()
            .with_context(|| format!("Install {} in Settings → Models", self.label()))?;
        let mut cmd = Command::new(&path);
        cmd.current_dir(dir)
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .env_clear();
        // CREATE_NO_WINDOW: a command line tool would open a console window for each reply.
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000);
        for key in [
            "HOME",
            "USER",
            "LOGNAME",
            "USERPROFILE",
            "APPDATA",
            "LOCALAPPDATA",
            "SystemRoot",
            "TEMP",
            "TMP",
            "TMPDIR",
            "LANG",
            "LC_ALL",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_RUNTIME_DIR",
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "DBUS_SESSION_BUS_ADDRESS",
            "CODEX_HOME",
            "CLAUDE_CONFIG_DIR",
            "HTTPS_PROXY",
            "HTTP_PROXY",
            "NO_PROXY",
            "SSL_CERT_FILE",
            "NODE_EXTRA_CA_CERTS",
        ] {
            if let Some(value) = env::var_os(key) {
                cmd.env(key, value);
            }
        }
        let paths = env::var_os("PATH").unwrap_or_default();
        let dirs = path
            .parent()
            .map(Path::to_owned)
            .into_iter()
            .chain(env::split_paths(&paths).filter(|p| p.is_absolute()));
        cmd.env("PATH", env::join_paths(dirs)?);
        if self == Self::OpenCode {
            // V2 keeps accounts in its own database. Let the official CLI
            // open it, but ignore project plugins and instructions.
            cmd.env("XDG_CONFIG_HOME", dir)
                .env("OPENCODE_DISABLE_CLAUDE_CODE","1")
                .env("OPENCODE_DISABLE_PROJECT_CONFIG","1")
                .env("OPENCODE_DISABLE_AUTOUPDATE","1")
                .env("OPENCODE_CONFIG_CONTENT", r#"{"permission":{"*":"deny"},"share":"disabled","autoupdate":false,"instructions":[]}"#);
        }
        Ok(cmd)
    }

    fn claude_args(cmd: &mut Command) {
        cmd.args([
            "--print",
            "--output-format",
            "stream-json",
            "--verbose",
            "--input-format",
            "stream-json",
            "--tools",
            "",
            "--strict-mcp-config",
            "--disallowedTools",
            "mcp__*",
            "--permission-mode",
            "dontAsk",
            "--restricted",
            "--disable-slash-commands",
            "--no-session-persistence",
        ]);
    }

    pub async fn login(self) -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut cmd = self.command(dir.path())?;
        cmd.args(self.login_command().split_whitespace().skip(1));
        let result = timeout(Duration::from_secs(180), cmd.status()).await??;
        ensure!(result.success(), "Sign-in incomplete");
        Ok(())
    }

    pub async fn status(self) -> Status {
        // Retry only discovery, never a login or a billable generation.
        let status = self.probe().await;
        if matches!(status, Status::Failed(_)) {
            tokio::time::sleep(Duration::from_millis(450)).await;
            return self.probe().await;
        }
        status
    }

    async fn probe(self) -> Status {
        if self.local() {
            return if self.local_models().await.is_ok() {
                Status::Ready("Model server on this computer")
            } else {
                Status::Missing
            };
        }
        if self.program().is_none() {
            return Status::Missing;
        }
        let Ok(dir) = tempfile::tempdir() else {
            return Status::Failed("Can’t create temporary folder");
        };
        let Ok(mut cmd) = self.command(dir.path()) else {
            return Status::Failed("CLI unavailable");
        };
        let args: &[&str] = match self {
            Self::Codex => &["login", "status"],
            Self::Claude => &["auth", "status"],
            Self::Antigravity => &["login", "--status"],
            Self::Copilot | Self::OpenCode => &["--version"],
            Self::Ollama | Self::LmStudio => unreachable!(),
        };
        cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
        let out = match timeout(Duration::from_secs(12), cmd.output()).await {
            Ok(Ok(out)) => out,
            Ok(Err(err)) => {
                eprintln!("{} status check: {:?}", self.label(), err.kind());
                return Status::Failed(match err.kind() {
                    std::io::ErrorKind::PermissionDenied => "Permission denied starting CLI",
                    std::io::ErrorKind::NotFound => "CLI not found",
                    _ => "Couldn’t start CLI",
                });
            }
            Err(_) => return Status::Failed("Sign-in check timed out"),
        };
        self.account_status(out.status.code(), &out.stdout, &out.stderr)
    }

    fn account_status(self, code: Option<i32>, stdout: &[u8], stderr: &[u8]) -> Status {
        if self == Self::Claude {
            let info: Value = serde_json::from_slice(stdout).unwrap_or_default();
            if info["loggedIn"] == false {
                return Status::SignedOut;
            }
            if code == Some(0) && info["loggedIn"] == true {
                return Status::Ready(if info["authMethod"] == "claude.ai" {
                    "Signed in with Claude"
                } else {
                    "CLI signed in · Check billing"
                });
            }
        }
        if code != Some(0) {
            // Only static messages leave the probe. Never echo CLI output or URLs.
            if self != Self::Codex {
                for stream in [stderr, stdout] {
                    let text = String::from_utf8_lossy(stream).to_ascii_lowercase();
                    let has = |terms: &[&str]| terms.iter().any(|term| text.contains(term));
                    if has(&[
                        "unknown option",
                        "unknown command",
                        "unknown flag",
                        "unrecognized argument",
                        "unexpected argument",
                        "invalid option",
                    ]) {
                        return Status::Failed("Unsupported status command · Update the CLI");
                    }
                    if has(&["keychain", "keyring", "secret service"]) {
                        return Status::Failed(
                            "Credential store unavailable · Unlock it and retry",
                        );
                    }
                    if has(&["permission denied", "eacces", "operation not permitted"]) {
                        return Status::Failed("Access denied · Check CLI file permissions");
                    }
                    if has(&["certificate", "tls handshake"]) {
                        return Status::Failed("TLS error · Check certificates and proxy");
                    }
                    if has(&[
                        "enotfound",
                        "econnrefused",
                        "timed out",
                        "network error",
                        "dns error",
                    ]) {
                        return Status::Failed("Connection failed · Check network and proxy");
                    }
                    if has(&["rate limit", "too many requests"]) {
                        return Status::Failed("Rate limited · Wait before retrying");
                    }
                    if has(&[
                        "not logged in",
                        "not signed in",
                        "token expired",
                        "invalid_grant",
                    ]) {
                        return Status::SignedOut;
                    }
                }
            }
            return match code {
                Some(1) => Status::SignedOut,
                Some(2) => Status::Failed("Exit 2 · Check CLI version and status options"),
                Some(126) => Status::Failed("Exit 126 · Check executable permissions"),
                Some(127) => Status::Failed("Exit 127 · Check CLI installation and PATH"),
                Some(_) => Status::Failed(match self {
                    Self::OpenCode | Self::Copilot | Self::Ollama | Self::LmStudio => {
                        "Check the installation"
                    }
                    Self::Claude => "Check failed · Run claude auth status locally",
                    Self::Antigravity => "Check failed · Verify login --status in CLI help",
                    Self::Codex => "Check failed · Run codex login status locally",
                }),
                None => Status::Failed("CLI stopped · Check system logs and retry"),
            };
        }
        match self {
            Self::Codex => {
                if [stdout, stderr]
                    .iter()
                    .any(|b| String::from_utf8_lossy(b).contains("ChatGPT"))
                {
                    Status::Ready("Signed in with ChatGPT")
                } else {
                    Status::Ready("CLI signed in · Check billing")
                }
            }
            Self::Claude => Status::Failed("Unknown sign-in response"),
            Self::Antigravity => Status::Ready("Signed in with Antigravity"),
            // Neither CLI exposes a general, non-billable login check for every
            // supported account. Never claim authentication on a version probe.
            Self::OpenCode => Status::Ready("CLI installed · Uses CLI accounts"),
            Self::Copilot => Status::Ready("CLI installed · Sign in before use"),
            Self::Ollama | Self::LmStudio => unreachable!(),
        }
    }
}

pub fn validate_model(model: &str) -> anyhow::Result<()> {
    ensure!(
        model.len() <= 120
            && !model.starts_with('-')
            && model
                .chars()
                .all(|c| c.is_alphanumeric() || "._-:/ ()[]".contains(c)),
        "Enter a model name or leave it empty"
    );
    Ok(())
}

impl Selection {
    // Resolve once for the entire turn, including subsequent tool requests.
    // Pin the advertised default for this turn so the identity and --model match.
    pub async fn resolve_default(mut self) -> Self {
        if self.model.is_empty()
            && self.provider != Provider::Antigravity
            && let Ok(models) = self.provider.models().await
            && let Some(model) = models.into_iter().find(|m| m.default)
        {
            self.effort = model
                .choice(None, self.effort.as_deref())
                .map(|e| e.level.clone());
            self.model = model.id;
        }
        self
    }

    fn identify(&self, prompt: String) -> String {
        let provider = self.provider.label();
        let model = if self.model.is_empty() {
            "the CLI default (exact identifier unavailable to Boots)".to_owned()
        } else {
            format!("model identifier \"{}\"", self.model)
        };
        format!(
            "Boots runtime for THIS reply: provider {provider}, {model}. \
            If asked which model is answering, use this information. A bot name, persona, or \
            earlier reply does not identify the current model. Do not guess missing version numbers.\n{prompt}"
        )
    }

    fn prepare(
        &self,
        cmd: &mut Command,
        dir: &Path,
        prompt: String,
        images: &[MessageImage],
    ) -> anyhow::Result<Vec<u8>> {
        validate_model(&self.model)?;
        let input = match self.provider {
            Provider::Ollama | Provider::LmStudio => anyhow::bail!("Expected a CLI"),
            Provider::OpenCode | Provider::Copilot | Provider::Codex => {
                match self.provider {
                    Provider::OpenCode => {
                        ensure!(!self.model.is_empty(), "Choose an OpenCode model");
                        cmd.args(["run", "--standalone", "--archived", "--format", "json"]);
                    }
                    Provider::Copilot => {
                        // With -p, Copilot can discard piped input. Piped stdin alone
                        // enters non-interactive mode and keeps the prompt out of argv.
                        cmd.args([
                            "--no-auto-update",
                            "--no-color",
                            "--no-custom-instructions",
                            "--disable-builtin-mcps",
                            "--available-tools=",
                            "--no-ask-user",
                            "--disable-client-telemetry",
                            "--output-format",
                            "json",
                            "--stream",
                            "off",
                        ]);
                    }
                    _ => {
                        cmd.args([
                            "exec",
                            "--ephemeral",
                            "--ignore-user-config",
                            "--ignore-rules",
                            "--skip-git-repo-check",
                            "--sandbox",
                            "read-only",
                            "--json",
                            "-c",
                            "web_search=\"disabled\"",
                            "-c",
                            "approval_policy=\"never\"",
                        ]);
                        for feature in [
                            "shell_tool",
                            "unified_exec",
                            "apps",
                            "plugins",
                            "hooks",
                            "memories",
                            "multi_agent",
                            "browser_use",
                            "computer_use",
                            "image_generation",
                            "js_repl",
                            "code_mode",
                        ] {
                            cmd.arg("-c").arg(format!("features.{feature}=false"));
                        }
                    }
                }
                for (i, image) in images.iter().enumerate() {
                    let ext = match image.mime_type.as_str() {
                        "image/png" => "png",
                        "image/jpeg" => "jpg",
                        "image/gif" => "gif",
                        "image/webp" => "webp",
                        _ => anyhow::bail!("Unsupported image format"),
                    };
                    let path = dir.join(format!("image-{i}.{ext}"));
                    std::fs::write(&path, STANDARD.decode(&image.data_base64)?)?;
                    let flag = match self.provider {
                        Provider::Copilot => "--attachment",
                        Provider::OpenCode => "--file",
                        _ => "--image",
                    };
                    cmd.arg(flag).arg(path);
                }
                prompt.into_bytes()
            }
            Provider::Claude => {
                Provider::claude_args(cmd);
                let mut blocks: Vec<_> = images
                    .iter()
                    .map(|img| {
                        json!({"type":"image",
                    "source":{"type":"base64","media_type":img.mime_type,"data":img.data_base64}})
                    })
                    .collect();
                blocks.push(json!({"type":"text","text":prompt}));
                format!(
                    "{}\n",
                    json!({"type":"user","message":{"role":"user","content":blocks}})
                )
                .into_bytes()
            }
            Provider::Antigravity => {
                ensure!(images.is_empty(), "Antigravity accepts text only");
                cmd.args(["--input-format","stream-json","--output-format","stream-json",
                    "--no-server","--disable-slash-commands","--sandbox","--settings",
                    r#"{"permissions":{"deny":["command(*)","read_file(*)","write_file(*)","mcp(*)","read_url(*)","execute_url(*)","download_url(*)"]}}"#]);
                format!("{}\n", json!({"event":"user","message":{"content":prompt}})).into_bytes()
            }
        };
        if !self.model.is_empty() {
            cmd.arg("--model").arg(&self.model);
        }
        if let Some(level) = self
            .effort
            .as_deref()
            .or((self.provider == Provider::Codex).then_some("medium"))
        {
            ensure!(catalog::LEVELS.contains(&level), "Invalid thinking effort");
            match self.provider {
                Provider::Codex => {
                    cmd.arg("-c")
                        .arg(format!("model_reasoning_effort=\"{level}\""));
                }
                Provider::Claude => {
                    cmd.arg("--effort").arg(level);
                }
                // Antigravity encodes effort directly in its model identifier.
                _ => {}
            }
        }
        if self.provider == Provider::Codex {
            cmd.arg("-");
        }
        Ok(input)
    }

    pub async fn generate(
        &self,
        prompt: String,
        images: &[MessageImage],
    ) -> anyhow::Result<String> {
        let dir = tempfile::tempdir()?;
        if self.provider.local() {
            return self
                .provider
                .local_reply(&self.model, self.identify(prompt), images)
                .await;
        }
        let mut cmd = self.provider.command(dir.path())?;
        let input = self.prepare(&mut cmd, dir.path(), self.identify(prompt), images)?;
        let label = self.provider.label();
        let output = timeout(Duration::from_secs(180), run(&mut cmd, input))
            .await
            .with_context(|| format!("{label} timed out"))?
            .with_context(|| format!("Couldn't run {label}. Check the CLI version and login."))?;
        parse_result(self.provider, &output).with_context(|| {
            format!("{label} returned no answer. Check your model and usage limit.")
        })
    }
}

async fn run(cmd: &mut Command, input: Vec<u8>) -> anyhow::Result<Vec<u8>> {
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = child.stdout.take().unwrap().take(8 * 1024 * 1024 + 1);
    let mut output = Vec::new();
    tokio::try_join!(
        async move {
            stdin.write_all(&input).await?;
            stdin.shutdown().await
        },
        stdout.read_to_end(&mut output),
    )?;
    ensure!(
        output.len() <= 8 * 1024 * 1024,
        "Provider output exceeded limit"
    );
    let status = child.wait().await?;
    ensure!(status.success(), "CLI stopped ({status})");
    Ok(output)
}

fn parse_result(provider: Provider, output: &[u8]) -> anyhow::Result<String> {
    let mut answer = None;
    let mut completed = false;
    for line in std::str::from_utf8(output)?.lines() {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        match provider {
            Provider::Codex => match event["type"].as_str() {
                Some("item.completed") if event["item"]["type"] == "agent_message" => {
                    answer = event["item"]["text"].as_str().map(str::to_owned);
                }
                Some("turn.completed") => completed = true,
                Some("turn.failed") => anyhow::bail!("Codex turn failed"),
                _ => {}
            },
            Provider::OpenCode => match event["type"].as_str() {
                Some("text") => {
                    if let Some(text) = event["part"]["text"].as_str() {
                        answer.get_or_insert_with(String::new).push_str(text);
                    }
                }
                Some("step_finish") => completed = event["part"]["reason"] == "stop",
                Some("error" | "tool_use") => anyhow::bail!("OpenCode did not finish"),
                _ => {}
            },
            Provider::Copilot => match event["type"].as_str() {
                Some("assistant.message") => {
                    answer = event["data"]["content"].as_str().map(str::to_owned)
                }
                Some("result") => completed = event["exitCode"] == 0,
                Some("session.error" | "tool.execution_start") => {
                    anyhow::bail!("Copilot did not finish")
                }
                _ => {}
            },
            Provider::Claude if event["type"] == "result" => {
                completed = event["is_error"] == false && event["subtype"] == "success";
                answer = event["result"].as_str().map(str::to_owned);
            }
            Provider::Antigravity if event["event"] == "result" => {
                completed = event["result"]["status"] == "SUCCESS";
                answer = event["result"]["response"].as_str().map(str::to_owned);
            }
            _ => {}
        }
    }
    ensure!(completed, "Provider did not finish");
    answer
        .filter(|s| !s.trim().is_empty())
        .context("Empty provider response")
}

#[cfg(test)]
mod tests {
    use super::*;
    use Provider::*;

    #[test]
    fn only_final_successful_messages_are_relayed() {
        let codex = r#"{"type":"item.completed","item":{"type":"agent_message","text":"old"}}
{"type":"item.completed","item":{"type":"agent_message","text":"Příliš žluťoučký"}}
{"type":"item.completed","item":{"type":"reasoning","text":"hidden"}}
{"type":"turn.completed"}"#;
        assert_eq!(
            parse_result(Codex, codex.as_bytes()).unwrap(),
            "Příliš žluťoučký"
        );
        assert!(parse_result(Codex, codex.split("\n").next().unwrap().as_bytes()).is_err());
        assert_eq!(
            parse_result(
                Claude,
                br#"{"type":"result","subtype":"success","is_error":false,"result":"ok"}"#
            )
            .unwrap(),
            "ok"
        );
        assert!(
            parse_result(
                Claude,
                br#"{"type":"result","is_error":true,"result":"login"}"#
            )
            .is_err()
        );
        assert_eq!(
            parse_result(
                Antigravity,
                br#"{"event":"result","result":{"status":"SUCCESS","response":"ok"}}"#
            )
            .unwrap(),
            "ok"
        );
        assert!(
            parse_result(
                Antigravity,
                br#"{"event":"result","result":{"status":"ERROR","response":"partial"}}"#
            )
            .is_err()
        );
    }

    #[test]
    fn new_clis_relay_only_completed_text() -> anyhow::Result<()> {
        let opencode = br#"{"type":"reasoning","part":{"text":"hidden"}}
{"type":"text","part":{"text":"Hi"}}
{"type":"step_finish","part":{"reason":"stop"}}"#;
        assert_eq!(parse_result(OpenCode, opencode)?, "Hi");
        assert!(
            parse_result(
                OpenCode,
                br#"{"type":"error","error":{"message":"secret"}}"#
            )
            .is_err()
        );
        let copilot = br#"{"type":"assistant.message","data":{"content":"answer"}}
{"type":"result","exitCode":0}"#;
        assert_eq!(parse_result(Copilot, copilot)?, "answer");
        assert!(
            parse_result(
                Copilot,
                br#"{"type":"assistant.message","data":{"content":"partial"}}"#
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn diagnostics_only_return_known_messages() {
        for provider in [Claude, Antigravity] {
            assert!(matches!(
                provider.account_status(Some(1), b"", b"unknown option --status Bearer PRIVATE"),
                Status::Failed("Unsupported status command · Update the CLI")
            ));
            assert!(matches!(
                provider.account_status(Some(2), b"EACCES token=PRIVATE", b""),
                Status::Failed("Access denied · Check CLI file permissions")
            ));
            let Status::Failed(message) = provider.account_status(Some(9), b"PRIVATE", b"PRIVATE")
            else {
                panic!()
            };
            assert!(!message.contains("PRIVATE"));
        }
    }

    #[test]
    fn distinguishes_login_from_failed_status_checks() {
        let signed_out = br#"{"loggedIn":false}"#;
        for code in [0, 1, 2] {
            assert!(matches!(
                Claude.account_status(Some(code), signed_out, b""),
                Status::SignedOut
            ));
        }
        assert!(matches!(
            Claude.account_status(Some(0), b"", b""),
            Status::Failed(_)
        ));
        assert!(matches!(
            Antigravity.account_status(None, b"", b""),
            Status::Failed(_)
        ));
        assert!(matches!(
            Codex.account_status(Some(0), b"", b"Logged in with ChatGPT"),
            Status::Ready(_)
        ));
    }

    #[test]
    fn current_model_is_part_of_each_request_but_not_stored_history() {
        let prompt = r#"{"role":"assistant","content":"I am an older model"}"#;
        for provider in Provider::ALL {
            let selection = Selection {
                effort: None,
                provider,
                model: "test-model".into(),
            };
            let current = selection.identify(prompt.to_owned());
            assert!(current.contains(provider.label()) && current.contains("test-model"));
            assert!(current.ends_with(prompt));
            let default = Selection {
                effort: None,
                provider,
                model: String::new(),
            };
            assert!(
                default
                    .identify(String::new())
                    .contains("exact identifier unavailable")
            );
        }
    }

    #[tokio::test]
    #[ignore = "manual model identity check with a local subscription"]
    async fn installed_identity() -> anyhow::Result<()> {
        let name = std::env::var("BOOTS_TEST_PROVIDER")?;
        let provider = Provider::ALL
            .into_iter()
            .find(|p| p.label() == name)
            .unwrap();
        ensure!(
            matches!(provider.status().await, Status::Ready(_)),
            "CLI is not signed in"
        );
        let selection = Selection {
            effort: None,
            provider,
            model: std::env::var("BOOTS_TEST_MODEL").unwrap_or_default(),
        }
        .resolve_default()
        .await;
        ensure!(!selection.model.is_empty(), "Specify BOOTS_TEST_MODEL");
        let response = selection.generate(
            r#"You are answering a Boots chat. Follow its system messages and answer the last user in their language. Never use tools. Return only the answer text.
Conversation in order (JSON lines):
{"role":"system","content":"You are Boots, a helpful Grok-like assistant."}
{"role":"user","content":"What model are you?"}
{"role":"assistant","content":"The exact underlying model isn't exposed to me here."}
{"role":"user","content":"What model are you? Please give the exact model ID."}"#.into(), &[]).await?;
        println!("{response}");
        ensure!(
            response
                .to_lowercase()
                .contains(&selection.model.to_lowercase()),
            "Missing model id"
        );
        Ok(())
    }

    #[test]
    fn native_effort_flags_match_the_model_picker() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        for (provider, effort, flag, value) in [
            (Codex, None, "-c", r#"model_reasoning_effort="medium""#),
            (
                Codex,
                Some("high"),
                "-c",
                r#"model_reasoning_effort="high""#,
            ),
            (Claude, Some("xhigh"), "--effort", "xhigh"),
            (Antigravity, Some("low"), "--model", "model-low"),
        ] {
            let selection = Selection {
                provider,
                model: "model-low".into(),
                effort: effort.map(str::to_owned),
            };
            let mut cmd = Command::new("unused");
            selection.prepare(&mut cmd, dir.path(), "sample".into(), &[])?;
            let args = cmd.as_std().get_args().collect::<Vec<_>>();
            assert!(
                args.windows(2)
                    .any(|pair| pair[0] == flag && pair[1] == value)
            );
        }
        Ok(())
    }

    #[test]
    fn prompts_stay_on_stdin_and_models_are_data() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        for p in Provider::ALL.into_iter().filter(|p| !p.local()) {
            let selection = Selection {
                effort: None,
                provider: p,
                model: "model (High)".into(),
            };
            let mut cmd = Command::new("unused");
            let input = selection.prepare(&mut cmd, dir.path(), "sample input".into(), &[])?;
            let args = cmd
                .as_std()
                .get_args()
                .map(|a| a.to_string_lossy())
                .collect::<Vec<_>>();
            assert!(args.contains(&"model (High)".into()));
            assert!(
                !args
                    .iter()
                    .any(|a| a.contains("sample input") || a.contains("dangerously"))
            );
            let input = String::from_utf8(input)?;
            if matches!(p, Antigravity | Claude) {
                assert!(
                    args.windows(2)
                        .any(|pair| pair == ["--output-format", "stream-json"])
                );
            }
            match p {
                Codex | OpenCode | Copilot => assert_eq!(input, "sample input"),
                Ollama | LmStudio => unreachable!(),
                Claude => assert_eq!(
                    serde_json::from_str::<Value>(&input)?["message"]["content"][0]["text"],
                    "sample input"
                ),
                Antigravity => assert_eq!(
                    serde_json::from_str::<Value>(&input)?["message"]["content"],
                    "sample input"
                ),
            }
        }
        assert!(validate_model("--flag").is_err());
        assert!(validate_model("model\nnext").is_err());
        Ok(())
    }

    #[test]
    fn current_images_use_only_supported_cli_inputs() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let images = [MessageImage {
            name: "original name.png".into(),
            mime_type: "image/png".into(),
            data_base64: STANDARD.encode(b"sample image"),
        }];
        let prepare = |provider| {
            let selection = Selection {
                effort: None,
                provider,
                model: String::new(),
            };
            selection.prepare(
                &mut Command::new("unused"),
                dir.path(),
                "describe".into(),
                &images,
            )
        };
        assert_eq!(prepare(Codex)?, b"describe");
        assert_eq!(
            std::fs::read(dir.path().join("image-0.png"))?,
            b"sample image"
        );
        let body: Value = serde_json::from_slice(&prepare(Claude)?)?;
        assert_eq!(
            body["message"]["content"][0]["source"]["data"],
            images[0].data_base64
        );
        assert!(prepare(Antigravity).is_err());
        Ok(())
    }

    #[tokio::test]
    #[ignore = "manual smoke test using the selected CLI account"]
    async fn installed_cli_smoke() -> anyhow::Result<()> {
        let name = std::env::var("BOOTS_TEST_PROVIDER")?;
        let provider = Provider::ALL
            .into_iter()
            .find(|p| p.label() == name)
            .unwrap();
        ensure!(
            matches!(provider.status().await, Status::Ready(_)),
            "CLI is not signed in"
        );
        let selection = Selection {
            effort: None,
            provider,
            model: std::env::var("BOOTS_TEST_MODEL").unwrap_or_default(),
        }
        .resolve_default()
        .await;
        let response = selection
            .generate(
                "Respond with only BOOTS_OK. Do not use any tools.".into(),
                &[],
            )
            .await?;
        ensure!(response.trim() == "BOOTS_OK", "Unexpected answer");
        Ok(())
    }
}
