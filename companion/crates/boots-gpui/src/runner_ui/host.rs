//! Sets up a computer host over SSH or on this machine.

use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::process::Stdio;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, Command},
};

macro_rules! source {
    ($path:literal) => {
        include_str!(concat!("../../../../../", $path))
    };
}
fn command() -> Command {
    let mut cmd = Command::new("/usr/bin/python3");
    cmd.args(["-I", "-c", source!("scripts/boots-lab.py")])
        .env("PATH", "/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin")
        .stderr(Stdio::null())
        .kill_on_drop(true);
    cmd
}

pub(super) async fn status() -> Result<String> {
    let out = command().arg("status").output().await?;
    ensure!(out.status.success(), "Could not check Lima.");
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn files() -> serde_json::Value {
    macro_rules! bundle {
        ($($path:literal),*) => {json!({$($path:source!($path)),*})};
    }
    let mut files = bundle!(
        "scripts/boots-setup.py",
        "scripts/boots-computer.py",
        "scripts/boots-web.py",
        "scripts/runner-probe.py",
        "scripts/boots-runner.py",
        "vm-runner/worker/SOURCES.sha256",
        "vm-runner/worker/Dockerfile",
        "vm-runner/worker/Dockerfile.kvm",
        "vm-runner/worker/.dockerignore",
        "vm-runner/worker/admin.py",
        "vm-runner/worker/bench.py",
        "vm-runner/worker/guest.py",
        "vm-runner/worker/vault.py",
        "vm-runner/worker/chromium-seccomp.json",
        "vm-runner/worker/boots-worker-v1",
        "vm-runner/worker/LICENSE.moby",
        "vm-runner/worker/desktop.py",
        "vm-runner/worker/appearance.py",
        "vm-runner/worker/boots.svg",
        "vm-runner/worker/OFL.txt",
        "vm-runner/worker/test_cli.py",
        "vm-runner/worker/test_limits.py",
        "vm-runner/worker/test_pair.py",
        "vm-runner/worker/test_vm.py",
        "vm-runner/worker/vm_guard.py",
        "vm-runner/worker/vm_guest.py",
        "vm-runner/worker/vm_pool.py",
        "vm-runner/worker/vm_transport.py",
        "vm-runner/worker/worker.py",
        "vm-runner/worker/policy.json",
        "vm-runner/worker/policy.kvm.json",
        "vm-runner/worker/README.md",
        "vm-runner/worker/SETUP.md",
        "vm-runner/worker/vm_init.sh"
    );
    use base64::Engine;
    files["vm-runner/worker/InstrumentSans.ttf"] = json!(
        base64::engine::general_purpose::STANDARD.encode(include_bytes!(
            "../../../../../vm-runner/worker/InstrumentSans.ttf"
        ))
    );
    files
}

pub(super) async fn prepare(origin: String, ssh: Option<String>) -> Result<Child> {
    let error = if ssh.is_some() {
        "Could not reach the Linux server. Check SSH key access, the known host and Python 3.11+ under a non-root account."
    } else {
        "Could not start boots-lab. Check Lima and local port 18443."
    };
    let mut child = command()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let config = json!({
        "template":source!("vm-runner/boots-lab.lima.yaml"),
        "guest":source!("scripts/boots-host.py"),
        "origin":origin, "ssh":ssh
    });
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(format!("{config}\n").as_bytes())
        .await?;
    let mut output = BufReader::new(child.stdout.take().unwrap()).lines();
    let first = output.next_line().await?;
    if let Some(reason) = first.as_deref().and_then(|s| s.strip_prefix("error:")) {
        anyhow::bail!("{}", reason.trim());
    }
    ensure!(first.as_deref() == Some("ready"), "{error}");
    // Drain the helper's small, non-secret status messages.
    tokio::spawn(async move { while let Ok(Some(_)) = output.next_line().await {} });
    Ok(child)
}

pub(super) async fn pair(mut child: Child, code: String) -> Result<Child> {
    let pipe = child.stdin.as_mut().context("Host launcher stopped.")?;
    let mut payload = serde_json::to_vec(&json!({"code":code,"files":files()}))?;
    payload.push(b'\n');
    pipe.write_all(&payload).await?;
    Ok(child)
}

#[test]
fn bundles_worker_manifest() {
    let files = files();
    for line in source!("vm-runner/worker/SOURCES.sha256").lines() {
        assert!(
            files[format!(
                "vm-runner/worker/{}",
                line.split_whitespace().last().unwrap()
            )]
            .is_string()
        );
    }
}
