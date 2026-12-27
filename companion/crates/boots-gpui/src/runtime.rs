use std::future::Future;
use std::sync::OnceLock;

use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

pub fn init() {
    let _ = runtime();
}

fn runtime() -> &'static Runtime {
    RUNTIME.get_or_init(|| {
        Runtime::new().expect("failed to create Tokio runtime for boots-client HTTP")
    })
}

/// Blocks the caller. Use `run` for requests on the GPUI foreground executor.
pub fn block_on<F: Future>(future: F) -> F::Output {
    runtime().block_on(future)
}

/// Keep both the HTTP request and the NDJSON decoder on Tokio workers.
/// A bounded queue lets GPUI consume bursts at frame rate without losing tool events.
pub fn reply_events(
    client: boots_client::BootsClient,
    session_id: String,
    continuation: String,
    text: String,
    images: Vec<boots_client::MessageImage>,
    selection: Option<crate::providers::Selection>,
    route: Option<boots_client::providers::ChatRoute>,
    reaction_to: Option<(i64, String)>,
) -> (
    futures::channel::mpsc::Receiver<anyhow::Result<boots_client::StreamItem>>,
    tokio::task::AbortHandle,
) {
    use boots_client::StreamItem;
    use futures::{SinkExt, StreamExt};

    let (mut tx, rx) = futures::channel::mpsc::channel(64);
    let worker = runtime().spawn(async move {
        let result = if let Some(selection) = selection {
            if !matches!(
                selection.provider.status().await,
                crate::providers::Status::Ready(_)
            ) {
                let _ = tx
                    .send(Err(anyhow::anyhow!(
                        "Check {} in Settings → Models",
                        selection.provider.label()
                    )))
                    .await;
                return;
            }
            let selection = selection.resolve_default().await;
            let local_images = std::sync::Arc::new(images.clone());
            client
                .post_desktop_visual(
                    &session_id,
                    &continuation,
                    &text,
                    images,
                    selection.provider != crate::providers::Provider::Antigravity,
                    reaction_to,
                    move |prompt, screen| {
                        let selection = selection.clone();
                        let mut images = local_images.clone();
                        if let Some(frame) = screen {
                            std::sync::Arc::make_mut(&mut images).push(frame);
                        }
                        async move { selection.generate(prompt, &images).await }
                    },
                )
                .await
        } else {
            client
                .post_routed_turn(&session_id, &continuation, &text, images, route, reaction_to)
                .await
        };
        let mut stream = match result {
            Ok(stream) => stream,
            Err(error) => {
                let _ = tx.send(Err(error)).await;
                return;
            }
        };
        while let Some(event) = stream.next().await {
            let finished = matches!(event, Ok(StreamItem::TurnCompleted { .. }) | Err(_));
            if tx.send(event).await.is_err() || finished {
                return;
            }
        }
        let _ = tx.send(Err(anyhow::anyhow!("Reply interrupted"))).await;
    });
    (rx, worker.abort_handle())
}

pub async fn run<T: Send + 'static>(
    request: impl Future<Output = anyhow::Result<T>> + Send + 'static,
) -> anyhow::Result<T> {
    runtime().spawn(request).await?
}

#[cfg(test)]
mod tests {
    use super::*;
    use boots_client::{BootsClient, StreamItem};
    use futures::{FutureExt, StreamExt};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    #[test]
    fn reply_yields_before_headers_and_between_events() {
        // The server waits for the consumer before sending each chunk.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = BootsClient::new(format!("http://{}", listener.local_addr().unwrap()))
            .with_token("test");
        let (advance, gate) = std::sync::mpsc::channel();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let timeout = Duration::from_secs(5);
            socket.set_read_timeout(Some(timeout)).unwrap();
            let mut reader = BufReader::new(&socket);
            let mut len = 0;
            for line in reader.by_ref().lines() {
                let line = line.unwrap();
                if line.is_empty() {
                    break;
                }
                if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                    len = value.trim().parse().unwrap();
                }
            }
            reader.read_exact(&mut vec![0; len]).unwrap();
            gate.recv_timeout(timeout).unwrap();
            write!(socket, "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n").unwrap();
            writeln!(socket, "{}", r#"{"type":"text.delta","text":"Hello"}"#).unwrap();
            gate.recv_timeout(timeout).unwrap();
            writeln!(
                socket,
                "{}",
                r#"{"type":"turn.completed","continuation_token":"next"}"#
            )
            .unwrap();
        });

        let (mut events, _) = reply_events(
            client,
            "chat".into(),
            "start".into(),
            "Hi".into(),
            vec![],
            None,
            None,
            None,
        );
        assert!(events.next().now_or_never().is_none());
        advance.send(()).unwrap();
        assert!(matches!(futures::executor::block_on(events.next()),
            Some(Ok(StreamItem::TextDelta(text))) if text == "Hello"));
        assert!(events.next().now_or_never().is_none());
        advance.send(()).unwrap();
        assert!(matches!(futures::executor::block_on(events.next()),
            Some(Ok(StreamItem::TurnCompleted { continuation_token })) if continuation_token == "next"));
        assert!(futures::executor::block_on(events.next()).is_none());
        server.join().unwrap();
    }
}

/// Dropping the GPUI consumer on sign-out cancels both the socket and reconnect timer.
pub fn live_events(
    client: boots_client::BootsClient,
) -> (
    futures::channel::mpsc::Receiver<boots_client::LiveEvent>,
    LiveConnection,
) {
    use futures::{SinkExt, StreamExt};

    let (mut tx, rx) = futures::channel::mpsc::channel(32);
    let worker = runtime().spawn(async move {
        let events = client.live_events();
        futures::pin_mut!(events);
        while let Some(event) = events.next().await {
            if tx.send(event).await.is_err() {
                break;
            }
        }
    });
    (rx, LiveConnection(worker))
}

pub struct LiveConnection(tokio::task::JoinHandle<()>);
impl Drop for LiveConnection {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub fn phone_provider(
    client: boots_client::BootsClient,
    provider: crate::providers::Provider,
    choices: tokio::sync::watch::Receiver<
        std::collections::HashMap<String, crate::providers::Selection>,
    >,
) -> LiveConnection {
    use crate::providers::{Provider, Selection, Status};
    use boots_client::providers::Provider as Remote;
    let remote = match provider {
        Provider::Codex => Remote::Codex,
        Provider::Claude => Remote::Claude,
        Provider::Antigravity => Remote::Antigravity,
        Provider::OpenCode => Remote::OpenCode,
        Provider::Copilot => Remote::Copilot,
        Provider::Ollama => Remote::Ollama,
        Provider::LmStudio => Remote::LmStudio,
    };
    LiveConnection(runtime().spawn(async move {
        loop {
            if matches!(provider.status().await, Status::Ready(_)) {
                let _ = client
                    .serve_provider(remote, |request| {
                        let selection = choices
                            .borrow()
                            .get(&request.bot_id)
                            .filter(|s| s.provider == provider)
                            .cloned()
                            .unwrap_or(Selection {
                                provider,
                                model: String::new(),
                                effort: None,
                            });
                        async move {
                            let selection = selection.resolve_default().await;
                            selection.generate(request.prompt, &request.images).await
                        }
                    })
                    .await;
            }
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        }
    }))
}
