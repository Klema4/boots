use axum::response::sse::{Event, Sse};
use futures::{StreamExt, stream::BoxStream};
use serde::Serialize;

use crate::openrouter::TurnEvent;

#[derive(Serialize)]
pub struct StreamEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub continuation_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connector: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
}

pub fn ndjson_line(event: &StreamEvent) -> String {
    format!("{}\n", serde_json::to_string(event).unwrap_or_default())
}

pub fn turn_started() -> StreamEvent {
    StreamEvent {
        event_type: "turn.started".into(),
        text: None,
        message: None,
        continuation_token: None,
        connector: None,
        tool: None,
        summary: None,
        ok: None,
    }
}

pub fn text_delta(text: &str) -> StreamEvent {
    StreamEvent {
        event_type: "text.delta".into(),
        text: Some(text.to_string()),
        message: None,
        continuation_token: None,
        connector: None,
        tool: None,
        summary: None,
        ok: None,
    }
}

pub fn tool_started(connector: &str, tool: &str, summary: &str) -> StreamEvent {
    StreamEvent {
        event_type: "tool.started".into(),
        text: None,
        message: None,
        continuation_token: None,
        connector: Some(connector.to_string()),
        tool: Some(tool.to_string()),
        summary: Some(summary.to_string()),
        ok: None,
    }
}

pub fn tool_completed(connector: &str, tool: &str, summary: &str, ok: bool) -> StreamEvent {
    StreamEvent {
        event_type: "tool.completed".into(),
        text: None,
        message: None,
        continuation_token: None,
        connector: Some(connector.to_string()),
        tool: Some(tool.to_string()),
        summary: Some(summary.to_string()),
        ok: Some(ok),
    }
}

pub fn turn_completed(continuation_token: &str) -> StreamEvent {
    StreamEvent {
        event_type: "turn.completed".into(),
        text: None,
        message: None,
        continuation_token: Some(continuation_token.to_string()),
        connector: None,
        tool: None,
        summary: None,
        ok: None,
    }
}

pub fn error_event(message: &str) -> StreamEvent {
    StreamEvent {
        event_type: "error".into(),
        text: None,
        message: Some(message.to_string()),
        continuation_token: None,
        connector: None,
        tool: None,
        summary: None,
        ok: None,
    }
}

pub fn into_ndjson_response(
    mut token_stream: BoxStream<'static, TurnEvent>,
    full_reply_sink: tokio::sync::oneshot::Sender<(String, bool, Option<boots_stream::Question>)>,
    persisted_rx: tokio::sync::oneshot::Receiver<()>,
    continuation_token: String,
) -> axum::response::Response {
    use axum::body::Body;
    use axum::response::Response;

    let stream = async_stream::stream! {
        yield Ok::<_, std::convert::Infallible>(ndjson_line(&turn_started()));
        let mut full = String::new();
        let mut explicit_memory = false;
        let mut question = None;
        while let Some(ev) = token_stream.next().await {
            match ev {
                TurnEvent::Question(q) => {
                    yield Ok(format!("{}\n", serde_json::json!({"type":"question","question":&q})));
                    question = Some(q);
                }
                TurnEvent::Failed(reason) => {
                    let message = format!("\n\n({reason})");
                    full.push_str(&message);
                    yield Ok(ndjson_line(&text_delta(&message)));
                }
                TurnEvent::TextDelta(delta) => {
                    full.push_str(&delta);
                    yield Ok(ndjson_line(&text_delta(&delta)));
                }
                TurnEvent::ToolStarted { connector, tool, summary } => {
                    yield Ok(ndjson_line(&tool_started(&connector, &tool, &summary)));
                }
                TurnEvent::ToolCompleted { connector, tool, summary, ok } => {
                    explicit_memory |= tool == crate::memory::TOOL;
                    yield Ok(ndjson_line(&tool_completed(&connector, &tool, &summary, ok)));
                }
            }
        }
        let _ = full_reply_sink.send((full, explicit_memory, question));
        let _ = persisted_rx.await;
        yield Ok(ndjson_line(&turn_completed(&continuation_token)));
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
#[tokio::test]
async fn question_survives_stream_and_persistence_handoff() {
    let q = boots_stream::Question {
        question: "Kdy?".into(),
        options: vec!["Dnes".into(), "Zítra".into()],
        multiple: false,
    };
    let stream = futures::stream::iter([
        TurnEvent::TextDelta(q.question.clone()),
        TurnEvent::Question(q.clone()),
    ]).boxed();
    let (tx, rx) = tokio::sync::oneshot::channel();
    let (done, persisted) = tokio::sync::oneshot::channel();
    let response = into_ndjson_response(stream, tx, persisted, "next".into());
    let read = axum::body::to_bytes(response.into_body(), 4096);
    let persist = async {
        let (text, _, question) = rx.await.unwrap();
        assert_eq!(text, q.question);
        assert_eq!(question.as_ref(), Some(&q));
        done.send(()).unwrap();
    };
    let (body, _) = tokio::join!(read, persist);
    let events: Vec<_> = std::str::from_utf8(&body.unwrap()).unwrap().lines()
        .filter_map(boots_stream::parse_ndjson_line).collect();
    assert_eq!(events[2].question.as_ref(), Some(&q));
    assert_eq!(events[3].event_type, "turn.completed");
}
