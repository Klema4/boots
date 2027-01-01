//! Streams a reply as lines of JSON. It goes on when the client disconnects.

mod bubbles;
use futures::{StreamExt, stream::BoxStream};
use serde::Serialize;

use crate::openrouter::TurnEvent;

#[derive(Default, Serialize)]
pub struct StreamEvent {
    #[serde(rename = "type")]
    event_type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    continuation_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    connector: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ok: Option<bool>,
}

fn ndjson_line(event: &StreamEvent) -> String {
    format!("{}\n", serde_json::to_string(event).unwrap_or_default())
}

fn turn_started() -> StreamEvent {
    StreamEvent { event_type: "turn.started", ..Default::default() }
}

fn text_delta(text: &str) -> StreamEvent {
    StreamEvent { event_type: "text.delta", text: Some(text.into()), ..Default::default() }
}

fn tool_started(connector: &str, tool: &str, summary: &str) -> StreamEvent {
    StreamEvent {
        event_type: "tool.started",
        connector: Some(connector.into()),
        tool: Some(tool.into()),
        summary: Some(summary.into()),
        ..Default::default()
    }
}

fn tool_completed(connector: &str, tool: &str, summary: &str, ok: bool) -> StreamEvent {
    StreamEvent {
        event_type: "tool.completed",
        ok: Some(ok),
        ..tool_started(connector, tool, summary)
    }
}

fn turn_completed(continuation_token: &str) -> StreamEvent {
    StreamEvent {
        event_type: "turn.completed",
        continuation_token: Some(continuation_token.into()),
        ..Default::default()
    }
}

#[derive(Default)]
pub struct TurnReply {
    pub previous: Vec<String>,
    pub full: String,
    pub tool_results: Vec<boots_stream::ToolResult>,
    pub question: Option<boots_stream::Question>,
    pub exchange: Option<boots_stream::BotExchange>,
}

pub fn into_ndjson_response(
    mut token_stream: BoxStream<'static, TurnEvent>,
    full_reply_sink: tokio::sync::oneshot::Sender<TurnReply>,
    persisted_rx: tokio::sync::oneshot::Receiver<()>,
    continuation_token: String,
    survive_disconnect: bool,
    split: bool,
) -> axum::response::Response {
    use axum::body::Body;
    use axum::response::Response;

    let stream = async_stream::stream! {
        yield Ok::<_, std::convert::Infallible>(ndjson_line(&turn_started()));
        let mut reply = TurnReply::default();
        let mut bubbles = bubbles::Bubbles::default();
        while let Some(ev) = token_stream.next().await {
            match ev {
                TurnEvent::DialogueUpdated(dialogue) => {
                    yield Ok(format!("{}\n", serde_json::json!({"type":"dialogue.updated","dialogue":dialogue})));
                }
                TurnEvent::Dialogue(ref dialogue) | TurnEvent::DialogueFinished(ref dialogue) => {
                    let done = matches!(ev, TurnEvent::DialogueFinished(_));
                    let route = format!("{} → {}", dialogue.sender, dialogue.recipient);
                    let mut summary = format!("Message\n{}", dialogue.message);
                    let event = if done {
                        let ok = dialogue.reply.is_some() && !dialogue.interrupted;
                        summary.push_str("\n\nReply\n");
                        summary.push_str(dialogue.reply.as_deref().unwrap_or("No reply received."));
                        for (i,text) in dialogue.followups.iter().enumerate() {
                            let speaker = if i % 2 == 0 { &dialogue.sender } else { &dialogue.recipient };
                            summary.push_str(&format!("\n\n{speaker}\n{text}"));
                        }
                        reply.exchange = Some(boots_stream::BotExchange {
                            dialogue: Some(dialogue.clone()), route: route.clone(), summary: summary.clone(), ok,
                        });
                        tool_completed(&route, crate::bot_messages::TOOL, &summary, ok)
                    } else {
                        tool_started(&route, crate::bot_messages::TOOL, &summary)
                    };
                    let mut frame = serde_json::json!(event);
                    frame["dialogue"] = serde_json::json!(dialogue);
                    yield Ok(format!("{frame}\n"));
                }
                TurnEvent::Question(q) => {
                    yield Ok(format!("{}\n", serde_json::json!({"type":"question","question":&q})));
                    reply.question = Some(q);
                }
                TurnEvent::Failed(reason) => {
                    let message = format!("\n\n({reason})");
                    reply.full.push_str(&message);
                    yield Ok(ndjson_line(&text_delta(&message)));
                }
                TurnEvent::TextDelta(delta) => {
                    let mut start = 0;
                    if split && reply.question.is_none() {
                        for end in bubbles.breaks(&delta) {
                            if start < end {
                                reply.full.push_str(&delta[start..end]);
                                yield Ok(ndjson_line(&text_delta(&delta[start..end])));
                            }
                            reply.previous.push(std::mem::take(&mut reply.full));
                            yield Ok(ndjson_line(&StreamEvent { event_type: "message.break", ..Default::default() }));
                            start = end;
                        }
                    }
                    reply.full.push_str(&delta[start..]);
                    yield Ok(ndjson_line(&text_delta(&delta[start..])));
                }
                TurnEvent::ToolStarted { connector, tool, summary } => {
                    yield Ok(ndjson_line(&tool_started(&connector, &tool, &summary)));
                }
                TurnEvent::ToolCompleted { connector, tool, summary, ok } => {
                    let line = ndjson_line(&tool_completed(&connector, &tool, &summary, ok));
                    if tool == crate::bot_messages::TOOL {
                        reply.exchange = Some(boots_stream::BotExchange {
                            dialogue: None, route: connector, summary, ok,
                        });
                    } else {
                        reply.tool_results.push(boots_stream::ToolResult { connector, tool, summary, ok });
                    }
                    yield Ok(line);
                }
            }
        }
        let _ = full_reply_sink.send(reply);
        if persisted_rx.await.is_ok() {
            yield Ok(ndjson_line(&turn_completed(&continuation_token)));
        } else {
            yield Ok(format!("{}\n", serde_json::json!({"type":"error","message":"Could not save this reply. Reopen the chat."})));
        }
    };

    let body = if survive_disconnect {
        // Phones drop the connection when the screen turns off. The reply continues here and
        // is saved, so the app finds it after reconnecting.
        let (lines, received) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            let mut stream = std::pin::pin!(stream);
            while let Some(line) = stream.next().await {
                let _ = lines.send(line);
            }
        });
        Body::from_stream(futures::stream::unfold(received, |mut received| async move {
            received.recv().await.map(|line| (line, received))
        }))
    } else {
        Body::from_stream(stream)
    };
    Response::builder()
        .header(axum::http::header::CONTENT_TYPE, "application/x-ndjson")
        // Reverse proxies must pass on each piece of text at once.
        .header("X-Accel-Buffering", "no")
        .header(axum::http::header::CACHE_CONTROL, "no-cache")
        .body(body)
        .unwrap()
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
    let response = into_ndjson_response(stream, tx, persisted, "next".into(), false, true);
    let read = axum::body::to_bytes(response.into_body(), 4096);
    let persist = async {
        let TurnReply { full: text, question, .. } = rx.await.unwrap();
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

#[tokio::test]
async fn reply_is_finished_after_the_client_disconnects() {
    let (next, mut parts) = tokio::sync::mpsc::unbounded_channel::<&str>();
    let stream = async_stream::stream! {
        while let Some(text) = parts.recv().await {
            yield TurnEvent::TextDelta(text.into());
        }
    };
    let (tx, rx) = tokio::sync::oneshot::channel();
    let (_done, persisted) = tokio::sync::oneshot::channel();
    let response = into_ndjson_response(stream.boxed(), tx, persisted, "next".into(), true, true);
    next.send("Ahoj").unwrap();
    drop(response);
    tokio::task::yield_now().await;
    next.send(" světe").unwrap();
    drop(next);
    assert_eq!(rx.await.unwrap().full, "Ahoj světe");
}
