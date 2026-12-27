use super::BootsClient;
pub use boots_stream::LiveEvent;
use futures::{SinkExt, StreamExt};
use std::time::Duration;
use tokio::time::timeout;
use tokio_tungstenite::{
    connect_async_with_config,
    tungstenite::{Message, client::IntoClientRequest, protocol::WebSocketConfig},
};

pub(super) type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

impl BootsClient {
    pub(super) async fn socket(&self, path: &str) -> anyhow::Result<Socket> {
        let mut url = reqwest::Url::parse(&format!("{}{path}", self.base_url()))?;
        let scheme = match url.scheme() {
            "http" => "ws",
            "https" => "wss",
            _ => anyhow::bail!("Expected HTTP or HTTPS server"),
        };
        url.set_scheme(scheme)
            .map_err(|_| anyhow::anyhow!("Invalid server URL"))?;
        let mut request = url.as_str().into_client_request()?;
        request.headers_mut().insert(
            "authorization",
            format!("Bearer {}", self.bearer()?).parse()?,
        );
        // Four base64-encoded phone photos can exceed the default 16 MiB frame.
        let config = path
            .starts_with("/v1/models/desktop/")
            .then(|| WebSocketConfig::default().max_frame_size(Some(32 * 1024 * 1024)));
        let (socket, _) = timeout(
            Duration::from_secs(12),
            connect_async_with_config(request, config, false),
        )
        .await??;
        Ok(socket)
    }

    pub async fn live(
        &self,
    ) -> anyhow::Result<impl futures::Stream<Item = LiveEvent> + Send + use<>> {
        let mut socket = self.socket("/v1/live").await?;
        Ok(async_stream::stream! {
            while let Ok(Some(Ok(frame)))=timeout(Duration::from_secs(60),socket.next()).await{
                match frame{
                    Message::Text(json)=>if let Ok(event)=serde_json::from_str(&json){yield event},
                    // tungstenite queues a pong on read.
                    Message::Ping(_)=>if socket.flush().await.is_err(){break},
                    Message::Close(_)=>break,
                    _=>{}
                }
            }
        })
    }
}

impl BootsClient {
    /// Each successful handshake starts with Sync, including after a network interruption.
    pub fn live_events(self) -> impl futures::Stream<Item = LiveEvent> + Send {
        async_stream::stream! {
            let mut retry = 1;
            loop {
                if let Ok(stream) = self.live().await {
                    futures::pin_mut!(stream);
                    while let Some(event) = stream.next().await {
                        retry = 1;
                        yield event;
                    }
                }
                tokio::time::sleep(Duration::from_secs(retry)).await;
                retry = (retry * 2).min(30);
            }
        }
    }
}

#[tokio::test]
async fn reconnects_after_socket_closes() -> anyhow::Result<()> {
    use tokio_tungstenite::accept_async;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let client =
        BootsClient::new(format!("http://{}", listener.local_addr()?)).with_token("test-device");
    let server = tokio::spawn(async move {
        for event in [LiveEvent::Sync, LiveEvent::Bots] {
            let (socket, _) = listener.accept().await.unwrap();
            let mut ws = accept_async(socket).await.unwrap();
            ws.send(Message::Text(serde_json::to_string(&event).unwrap().into()))
                .await
                .unwrap();
            ws.close(None).await.unwrap();
        }
    });
    let events = client.live_events();
    futures::pin_mut!(events);
    assert_eq!(
        timeout(Duration::from_secs(3), events.next()).await?,
        Some(LiveEvent::Sync)
    );
    assert_eq!(
        timeout(Duration::from_secs(4), events.next()).await?,
        Some(LiveEvent::Bots)
    );
    server.await?;
    Ok(())
}
