//! Trusted supervisor-side transport for the separate Docker and QEMU/KVM worker.
//! Only use authorized jobs and reviewed operations. Never expose this pipe to a model.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::HashMap, process::Stdio, time::Duration};
use tokio::{
    io::{self, AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    process::Command,
    time::{Instant, sleep_until, timeout},
};
use uuid::Uuid;

#[derive(Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Operation {
    Status {},
    Shell { cmd: String },
    Browse { url: String, name: String },
    Download { url: String, name: String },
    Export { name: String },
    Stop {},
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id: Uuid,
    workspace: String,
    operation: Operation,
}

fn encode(line: &str) -> Result<(Uuid, String)> {
    let req: Request = serde_json::from_str(line)?;
    ensure!(
        req.workspace.len() == 48
            && req
                .workspace
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
        "invalid workspace"
    );
    let mut value = serde_json::to_value(req.operation)?;
    value["id"] = json!(req.id);
    value["agent"] = json!(req.workspace);
    let frame = format!("{value}\n");
    ensure!(frame.len() <= 16384, "worker request too large");
    Ok((req.id, frame))
}

async fn send(out: &mut (impl AsyncWrite + Unpin), line: &str) -> Result<()> {
    out.write_all(line.as_bytes()).await?;
    out.flush().await?;
    Ok(())
}

// The caller owns authorization, generation checks, cancellation and heartbeats.
// Replies can arrive out of order. Never retry a possibly executed operation.
async fn relay(
    input: impl AsyncBufRead + Unpin,
    mut output: impl AsyncWrite + Unpin,
    mut worker: impl AsyncWrite + Unpin,
    replies: impl AsyncBufRead + Unpin,
) -> Result<()> {
    let mut input = input.lines();
    let mut replies = replies.lines();
    let mut pending = HashMap::<Uuid, Instant>::new();
    let mut eof = false;
    while !eof || !pending.is_empty() {
        let until = Instant::now() + Duration::from_secs(300);
        let deadline = pending.values().copied().min().unwrap_or(until);
        tokio::select! {
            _=sleep_until(deadline), if !pending.is_empty() => anyhow::bail!("worker timeout"),
            line=input.next_line(), if !eof && pending.len()<17 => {
                let Some(line)=line? else {eof=true;continue};
                let (id,frame)=encode(&line)?;
                ensure!(pending.insert(id,until).is_none(),"duplicate request id");
                send(&mut worker,&frame).await?;
            }
            line=replies.next_line()=>{
                let line=line?.context("worker disconnected")?;
                let reply:Value=serde_json::from_str(&line)?;
                let id:Uuid=serde_json::from_value(reply["id"].clone())?;
                ensure!(pending.remove(&id).is_some(),"unknown response id");
                ensure!(reply["result"].is_object() ^ reply["error"].is_string(),"invalid worker reply");
                // The trusted supervisor consumes path locally. It must not be sent to chat.
                send(&mut output,&format!("{reply}\n")).await?;
            }
        }
    }
    worker.shutdown().await?;
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    ensure!(
        args.len() == 4 && (args[3] == "docker" || args[3] == "kvm"),
        "expected worker.py, policy, state directory and docker or kvm"
    );
    let mut command = Command::new("python3");
    command
        .args(["-E", "-s"])
        .arg(&args[0])
        .arg("--backend")
        .arg(&args[3])
        .arg("--policy")
        .arg(&args[1])
        .arg("--state")
        .arg(std::path::Path::new(&args[2]).join(&args[3]))
        .env_clear()
        .env("PATH", "/usr/local/bin:/usr/bin:/bin");
    for name in [
        "HOME",
        "LANG",
        "XDG_RUNTIME_DIR",
        "DBUS_SESSION_BUS_ADDRESS",
    ] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let result = relay(
        BufReader::new(io::stdin()),
        io::stdout(),
        child.stdin.take().unwrap(),
        BufReader::new(child.stdout.take().unwrap()),
    )
    .await;
    // EOF gives worker.py a chance to clean up its own containers.
    let status = timeout(Duration::from_secs(300), child.wait()).await??;
    result?;
    ensure!(status.success(), "worker exited with {status}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn worker_protocol_handles_out_of_order_replies() -> Result<()> {
        let ops = [
            json!({"op":"status"}),
            json!({"op":"shell","cmd":"id"}),
            json!({"op":"browse","url":"https://example.com/","name":"page.png"}),
            json!({"op":"download","url":"https://example.com/","name":"page.html"}),
            json!({"op":"export","name":"page.png"}),
            json!({"op":"stop"}),
        ];
        let mut input = String::new();
        let mut ids = Vec::new();
        for (i, op) in ops.iter().enumerate() {
            let id = Uuid::now_v7();
            ids.push(id);
            let line = json!({"id":id,"workspace":format!("{i:048x}"),"operation":op});
            input.push_str(&format!("{line}\n"));
        }
        let (worker, mut peer) = io::duplex(8192);
        let (read, write) = io::split(worker);
        let mut output = vec![];
        let fixture = async {
            let (r, mut w) = io::split(&mut peer);
            let mut lines = BufReader::new(r).lines();
            for (i, op) in ops.iter().enumerate() {
                let frame: Value = serde_json::from_str(&lines.next_line().await?.unwrap())?;
                assert_eq!(frame["op"], op["op"]);
                assert_eq!(frame["agent"], format!("{i:048x}"));
                assert_eq!(frame["id"], json!(ids[i]));
                assert!(frame.get("workspace").is_none());
            }
            for i in (0..6).rev() {
                let mut reply = match i {
                    1 => json!({"error":"busy"}),
                    2 => json!({"error":"capacity"}),
                    4 => {
                        json!({"result":{"path":"/private/example.bin","name":"page.png","bytes":42,"sha256":"0".repeat(64)}})
                    }
                    _ => json!({"result":{"running":false}}),
                };
                reply["id"] = json!(ids[i]);
                send(&mut w, &format!("{reply}\n")).await?;
            }
            Ok::<_, anyhow::Error>(())
        };
        let bridge = relay(input.as_bytes(), &mut output, write, BufReader::new(read));
        timeout(Duration::from_secs(3), async {
            tokio::try_join!(fixture, bridge)
        })
        .await??;
        let replies: Vec<Value> = std::str::from_utf8(&output)?
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(replies.len(), 6);
        for (i, reply) in replies.iter().rev().enumerate() {
            assert_eq!(reply["id"], json!(ids[i]))
        }
        assert_eq!(replies[1]["result"]["bytes"], 42);
        assert_eq!(replies[3]["error"], "capacity");
        assert_eq!(replies[4]["error"], "busy");
        Ok(())
    }
    #[test]
    fn rejects_scope_injection_and_oversize_input() {
        for operation in [
            json!({"op":"status","agent":"other"}),
            json!({"op":"benchmark"}),
            json!({"op":"shell","cmd":"a".repeat(16384)}),
        ] {
            assert!(
                encode(
                    &json!({"id":Uuid::now_v7(),"workspace":"a".repeat(48),"operation":operation})
                        .to_string()
                )
                .is_err()
            );
        }
    }
}
