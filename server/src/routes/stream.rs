use axum::response::sse::{Event, Sse};
use futures::{StreamExt, stream::BoxStream};
use serde::Serialize;

#[derive(Serialize)]
pub struct StreamEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

pub fn ndjson_line(event: &StreamEvent) -> String {
    format!("{}\n", serde_json::to_string(event).unwrap_or_default())
}

pub fn turn_started() -> StreamEvent {
    StreamEvent {
        event_type: "turn.started".into(),
        text: None,
        message: None,
    }
}

pub fn text_delta(text: &str) -> StreamEvent {
    StreamEvent {
        event_type: "text.delta".into(),
        text: Some(text.to_string()),
        message: None,
    }
}

pub fn turn_completed() -> StreamEvent {
    StreamEvent {
        event_type: "turn.completed".into(),
        text: None,
        message: None,
    }
}

pub fn error_event(message: &str) -> StreamEvent {
    StreamEvent {
        event_type: "error".into(),
        text: None,
        message: Some(message.to_string()),
    }
}

pub fn into_ndjson_response(
    mut token_stream: BoxStream<'static, String>,
    full_reply_sink: tokio::sync::oneshot::Sender<String>,
) -> axum::response::Response {
    use axum::body::Body;
    use axum::response::Response;

    let stream = async_stream::stream! {
        yield Ok::<_, std::convert::Infallible>(ndjson_line(&turn_started()));
        let mut full = String::new();
        while let Some(delta) = token_stream.next().await {
            full.push_str(&delta);
            yield Ok(ndjson_line(&text_delta(&delta)));
        }
        let _ = full_reply_sink.send(full);
        yield Ok(ndjson_line(&turn_completed()));
    };

    Response::builder()
        .header(axum::http::header::CONTENT_TYPE, "application/x-ndjson")
        .body(Body::from_stream(stream))
        .unwrap()
}

#[allow(dead_code)]
pub fn into_sse(
    mut token_stream: BoxStream<'static, String>,
) -> Sse<impl futures::Stream<Item = Result<Event, std::convert::Infallible>>> {
    let stream = async_stream::stream! {
        while let Some(delta) = token_stream.next().await {
            yield Ok(Event::default().data(delta));
        }
    };
    Sse::new(stream)
}