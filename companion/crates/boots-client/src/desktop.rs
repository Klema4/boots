use super::{BootsClient, MessageImage, MessageStream, PostMessageBody, stream_item};
use anyhow::{Context, ensure};
use futures::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;

impl BootsClient {
    /// Only a user-initiated desktop turn may invoke the local provider. The
    /// server supplies context, never a command, model, path or CLI options.
    pub async fn post_desktop_message<F, Fut>(
        &self,
        session_id: &str,
        continuation_token: &str,
        message: &str,
        images: Vec<MessageImage>,
        mut generate: F,
    ) -> anyhow::Result<MessageStream>
    where
        F: FnMut(String) -> Fut + Send + 'static,
        Fut: Future<Output = anyhow::Result<String>> + Send + 'static,
    {
        self.post_desktop_visual(
            session_id,
            continuation_token,
            message,
            images,
            false,
            None,
            move |prompt, _| generate(prompt),
        )
        .await
    }

    pub async fn post_desktop_visual<F, Fut>(
        &self,
        session_id: &str,
        continuation_token: &str,
        message: &str,
        images: Vec<MessageImage>,
        computer_images: bool,
        reaction_to: Option<(i64, String)>,
        mut generate: F,
    ) -> anyhow::Result<MessageStream>
    where
        F: FnMut(String, Option<MessageImage>) -> Fut + Send + 'static,
        Fut: Future<Output = anyhow::Result<String>> + Send + 'static,
    {
        let mut ws = self
            .socket(&format!("/v1/sessions/{session_id}/desktop"))
            .await
            .context("Desktop providers need a current Boots server with WebSockets")?;
        let body = serde_json::to_string(&PostMessageBody {
            reaction_to,
            route: None,
            computer_images,
            timezone: iana_time_zone::get_timezone().ok(),
            continuation_token,
            message,
            images,
        })?;
        timeout(Duration::from_secs(30), ws.send(Message::Text(body.into()))).await??;
        Ok(Box::pin(async_stream::try_stream! {
            let mut requests = 0;
            let mut request_limit = 6;
            loop {
                let frame = timeout(Duration::from_secs(90), ws.next())
                    .await?.context("Chat interrupted")??;
                let data = match frame {
                    Message::Text(data) => data,
                    Message::Ping(_) => { ws.flush().await?; continue; }
                    Message::Pong(_) => continue,
                    _ => Err(anyhow::anyhow!("Chat connection closed"))?,
                };
                let event: boots_stream::StreamEvent = serde_json::from_str(&data)?;
                if event.event_type == "provider.generate" {
                    requests += 1;
                    if requests > request_limit {
                        Err(anyhow::anyhow!("Too many requests in one turn"))?;
                    }
                    let prompt = event.text.context("Missing prompt")?;
                    let screen=if let Some(data)=event.computer_jpeg {
                        if !computer_images || requests<2 || data.len()>61440 {
                            Err(anyhow::anyhow!("Unexpected computer image"))?;
                        }
                        Some(MessageImage{name:"desktop.jpg".into(),mime_type:"image/jpeg".into(),data_base64:data})
                    } else {None};
                    let reply = wait_for_reply(&mut ws, generate(prompt,screen)).await?;
                    check_reply(&reply)?;
                    timeout(Duration::from_secs(15), ws.send(Message::Text(reply.into()))).await??;
                } else if let Some(item) = stream_item(event) {
                    let item = item?;
                    // A dialogue uses one call per message plus a final summary.
                    // Ordinary tool turns retain their six-request ceiling.
                    if requests == 1 && matches!(&item, super::StreamItem::ToolStarted {
                        tool, dialogue: Some(_), ..
                    } if tool == "message_bot") {
                        request_limit = 2 * boots_stream::MAX_DIALOGUE_ROUNDS + 1;
                    }
                    let done = matches!(item, super::StreamItem::TurnCompleted { .. });
                    yield item;
                    if done { break; }
                }
            }
        }))
    }
}

pub(super) fn check_reply(reply: &str) -> anyhow::Result<()> {
    ensure!(!reply.trim().is_empty(), "Provider returned an empty reply");
    ensure!(reply.len() <= 1024 * 1024, "Provider reply is too long");
    Ok(())
}

// Keep idle proxies alive and drop the child as soon as the server leaves.
pub(super) async fn wait_for_reply(
    ws: &mut super::live::Socket,
    pending: impl Future<Output = anyhow::Result<String>>,
) -> anyhow::Result<String> {
    tokio::pin!(pending);
    loop {
        tokio::select! {
            result = &mut pending => return result,
            frame = ws.next() => match frame {
                Some(Ok(Message::Ping(_))) => ws.flush().await?,
                Some(Ok(Message::Pong(_))) => {},
                _ => anyhow::bail!("Chat connection closed"),
            },
            _ = tokio::time::sleep(Duration::from_secs(25)) => {
                timeout(Duration::from_secs(10), ws.send(Message::Ping(Default::default()))).await??;
            }
        }
    }
}
