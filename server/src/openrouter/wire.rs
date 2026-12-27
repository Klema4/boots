//! Translate only at the API boundary. All providers go through Boots' existing
//! tool dispatch, permissions, cancellation, and history persistence.
use super::{
    ChatMessage, ChatRequest, MessageContent, StreamDelta, ToolDefinition, providers::Protocol,
};
use anyhow::{Context, ensure};
use serde_json::{Value, json};

pub(super) fn body(
    protocol: Protocol,
    model: &str,
    history: &[ChatMessage],
    tools: Option<&[ToolDefinition]>,
) -> anyhow::Result<Value> {
    if protocol == Protocol::Chat {
        return Ok(serde_json::to_value(ChatRequest {
            model,
            messages: history,
            stream: true,
            tools,
            temperature: None,
            max_tokens: None,
        })?);
    }
    let mut system = Vec::new();
    let mut messages = vec![];
    let mut names = std::collections::HashMap::new();
    for m in history {
        if m.role == "system" {
            if let Some(MessageContent::Text(s)) = &m.content {
                system.push(s.as_str());
            }
            continue;
        }
        let assistant = m.role == "assistant";
        let mut blocks = vec![];
        if let Some(id) = &m.tool_call_id {
            let Some(MessageContent::Text(result)) = &m.content else {
                anyhow::bail!("Invalid tool result")
            };
            match protocol {
                Protocol::Responses => {
                    messages.push(json!({"type":"function_call_output","call_id":id,"output":result}));
                    continue;
                }
                Protocol::Messages => blocks.push(json!({"type":"tool_result","tool_use_id":id,"content":result})),
                Protocol::Google => blocks.push(json!({"functionResponse":{"name":names.get(id.as_str()).context("Missing function")?,"response":{"result":result}}})),
                _ => unreachable!(),
            }
        } else {
            let text = |s: &str| match protocol {
                Protocol::Responses => {
                    json!({"type":if assistant {"output_text"} else {"input_text"},"text":s})
                }
                Protocol::Messages => json!({"type":"text","text":s}),
                _ => json!({"text":s}),
            };
            match &m.content {
                Some(MessageContent::Text(s)) if !s.is_empty() => blocks.push(text(s)),
                Some(MessageContent::Parts(parts)) => {
                    for part in parts {
                        match part {
                            super::ContentPart::Text { text: s } => blocks.push(text(s)),
                            super::ContentPart::ImageUrl { image_url } => {
                                let (mime, data) = image_url
                                    .url
                                    .strip_prefix("data:")
                                    .and_then(|v| v.split_once(";base64,"))
                                    .context("Invalid image")?;
                                blocks.push(match protocol {
                                    Protocol::Messages => json!({
                                        "type":"image",
                                        "source":{"type":"base64","media_type":mime,"data":data}
                                    }),
                                    Protocol::Google => {
                                        json!({"inlineData":{"mimeType":mime,"data":data}})
                                    }
                                    _ => json!({"type":"input_image","image_url":image_url.url}),
                                });
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if protocol == Protocol::Responses && !blocks.is_empty() {
            messages.push(json!({"role":m.role,"content":blocks}));
        }
        for call in m.tool_calls.iter().flatten() {
            let f = &call.function;
            names.insert(call.id.as_str(), &f.name);
            if protocol == Protocol::Responses {
                messages.push(json!({"type":"function_call","call_id":call.id,"name":f.name,"arguments":f.arguments}));
                continue;
            }
            let args: Value = serde_json::from_str(&f.arguments).unwrap_or_else(|_| json!({}));
            if protocol == Protocol::Messages {
                blocks.push(json!({"type":"tool_use","id":call.id,"name":f.name,"input":args}));
            } else {
                let mut part = json!({"functionCall":{"name":f.name,"args":args}});
                if let Some(signature) = &call.extra_content {
                    part["thoughtSignature"] = signature["google"]["thought_signature"].clone();
                }
                blocks.push(part);
            }
        }
        if protocol == Protocol::Responses || blocks.is_empty() {
            continue;
        }
        // Consecutive tool results belong in one user turn.
        let role = if !assistant {
            "user"
        } else if protocol == Protocol::Google {
            "model"
        } else {
            "assistant"
        };
        let field = if protocol == Protocol::Google {
            "parts"
        } else {
            "content"
        };
        if let Some(last) = messages.last_mut()
            && last["role"] == role
        {
            last[field]
                .as_array_mut()
                .context("Expected parts")?
                .extend(blocks);
        } else {
            messages.push(json!({"role":role,(field):blocks}));
        }
    }
    let system = system.join("\n\n");
    let mut request = match protocol {
        Protocol::Responses => {
            json!({"model":model,"store":false,"instructions":system,"input":messages,"stream":true})
        }
        Protocol::Messages => {
            json!({"model":model,"max_tokens":8192,"system":system,"messages":messages,"stream":true})
        }
        Protocol::Google => {
            json!({"systemInstruction":{"parts":[{"text":system}]},"contents":messages})
        }
        _ => unreachable!(),
    };
    if let Some(defs) = tools {
        let fns: Vec<_> = defs.iter().map(|t| {
            let f = &t.function;
            match protocol {
                Protocol::Messages => json!({"name":f.name,"description":f.description,"input_schema":f.parameters}),
                Protocol::Responses => json!({"type":"function","name":f.name,"description":f.description,"parameters":f.parameters,"strict":false}),
                _ => json!({"name":f.name,"description":f.description,"parametersJsonSchema":f.parameters}),
            }
        }).collect();
        request["tools"] = if protocol == Protocol::Google {
            json!([{"functionDeclarations":fns}])
        } else {
            Value::Array(fns)
        };
    }
    Ok(request)
}

#[derive(Default)]
pub(super) struct Decoder {
    google_index: usize,
    pub done: bool,
}

impl Decoder {
    pub fn decode(
        &mut self,
        protocol: Protocol,
        event: Value,
    ) -> anyhow::Result<Option<StreamDelta>> {
        ensure!(event["error"].is_null(), "Provider stream error");
        let kind = event["type"].as_str().unwrap_or_default();
        let delta = match protocol {
            Protocol::Chat => {
                let choice = &event["choices"][0];
                ensure!(
                    !matches!(
                        choice["finish_reason"].as_str(),
                        Some("error" | "length" | "content_filter")
                    ) && choice["error"].is_null(),
                    "Provider stream error"
                );
                if !choice["finish_reason"].is_null() {
                    self.done = true;
                }
                if !choice["delta"].is_object() {
                    return Ok(None);
                }
                choice["delta"].clone()
            }
            Protocol::Messages => {
                let b = &event["content_block"];
                let d = &event["delta"];
                match kind {
                    "message_delta"
                        if matches!(d["stop_reason"].as_str(), Some("max_tokens" | "refusal")) =>
                    {
                        anyhow::bail!("Generation stopped")
                    }
                    "message_stop" => {
                        self.done = true;
                        return Ok(None);
                    }
                    "content_block_start" if b["type"] == "tool_use" => {
                        json!({"tool_calls":[{"index":event["index"],"id":b["id"],"function":{"name":b["name"]}}]})
                    }
                    "content_block_delta" if d["type"] == "input_json_delta" => {
                        json!({"tool_calls":[{"index":event["index"],"function":{"arguments":d["partial_json"]}}]})
                    }
                    "content_block_delta" if d["type"] == "text_delta" => {
                        json!({"content":d["text"]})
                    }
                    _ => return Ok(None),
                }
            }
            Protocol::Responses => match kind {
                "response.failed" | "response.incomplete" | "error" => {
                    anyhow::bail!("Response incomplete")
                }
                "response.completed" => {
                    self.done = true;
                    return Ok(None);
                }
                "response.output_text.delta" | "response.refusal.delta" => {
                    json!({"content":event["delta"]})
                }
                // The completed item contains the full arguments. Never run a
                // partial tool call on disconnect or an incomplete response.
                "response.output_item.done" if event["item"]["type"] == "function_call" => {
                    let item = &event["item"];
                    json!({"tool_calls":[{"index":event["output_index"],"id":item["call_id"],"function":{"name":item["name"],"arguments":item["arguments"]}}]})
                }
                _ => return Ok(None),
            },
            Protocol::Google => {
                let candidate = &event["candidates"][0];
                if !candidate["finishReason"].is_null() {
                    ensure!(candidate["finishReason"] == "STOP", "Generation stopped");
                    self.done = true;
                }
                let mut text = String::new();
                let mut calls = vec![];
                for part in candidate["content"]["parts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                {
                    if part["thought"] == true {
                        continue;
                    }
                    text.push_str(part["text"].as_str().unwrap_or_default());
                    let call = &part["functionCall"];
                    if call.is_object() {
                        let i = self.google_index;
                        self.google_index += 1;
                        let mut delta = json!({"index":i,"id":format!("call_{i}"),"function":{"name":call["name"],"arguments":call["args"].to_string()}});
                        if let Some(value) = part["thoughtSignature"].as_str() {
                            delta["extra_content"] = json!({"google":{"thought_signature":value}});
                        }
                        calls.push(delta);
                    }
                }
                json!({"content":text,"tool_calls":calls})
            }
        };
        Ok(Some(serde_json::from_value(delta)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::openrouter::{
        ChatMessage, ContentPart, ImageUrl, ToolCall, ToolCallFunction, response_deltas,
    };
    use futures::TryStreamExt;

    #[test]
    fn history_images_and_tool_results_follow_the_native_schema() -> anyhow::Result<()> {
        let messages = vec![
            ChatMessage::text("system", "one"),
            ChatMessage::text("system", "two"),
            ChatMessage::parts(
                "user",
                vec![
                    ContentPart::Text {
                        text: "inspect".into(),
                    },
                    ContentPart::ImageUrl {
                        image_url: ImageUrl {
                            url: "data:image/png;base64,Ynll".into(),
                        },
                    },
                ],
            ),
            ChatMessage::assistant_tool_calls(
                None,
                vec![ToolCall {
                    id: "t0".into(),
                    call_type: "function".into(),
                    extra_content: Some(json!({"google":{"thought_signature":"sig"}})),
                    function: ToolCallFunction {
                        name: "read".into(),
                        arguments: r#"{"count":2}"#.into(),
                    },
                }],
            ),
            ChatMessage::tool_result("t0", "data"),
        ];
        let tools = [crate::questions::definition()];
        let body_for = |p| body(p, "my-model", &messages, Some(&tools));
        let m = body_for(Protocol::Messages)?;
        assert_eq!(m["system"], "one\n\ntwo");
        assert_eq!(m["messages"][0]["content"][1]["source"]["data"], "Ynll");
        assert_eq!(m["messages"][1]["content"][0]["input"]["count"], 2);
        assert_eq!(m["messages"][2]["content"][0]["tool_use_id"], "t0");
        assert!(m["tools"][0]["input_schema"].is_object());
        let r = body_for(Protocol::Responses)?;
        assert_eq!(r["store"], false);
        assert_eq!(r["input"][0]["content"][1]["type"], "input_image");
        assert_eq!(r["input"][1]["call_id"], "t0");
        assert_eq!(r["input"][2]["type"], "function_call_output");
        assert_eq!(r["input"][2]["output"], "data");
        let g = body_for(Protocol::Google)?;
        assert_eq!(g["contents"][1]["parts"][0]["thoughtSignature"], "sig");
        assert_eq!(
            g["contents"][2]["parts"][0]["functionResponse"]["name"],
            "read"
        );
        let c = body_for(Protocol::Chat)?;
        assert_eq!(
            c["messages"][3]["tool_calls"][0]["extra_content"]["google"]["thought_signature"],
            "sig"
        );
        Ok(())
    }

    async fn decode(protocol: Protocol, events: Vec<Value>) -> anyhow::Result<Vec<StreamDelta>> {
        let frames = events
            .into_iter()
            .map(|event| format!("event: update\r\ndata:{event}\r\n\r\n"))
            .collect::<String>();
        let response = axum::http::Response::new(reqwest::Body::from(frames));
        response_deltas(response.into(), protocol)
            .try_collect()
            .await
    }

    #[tokio::test]
    async fn native_streams_keep_tool_ids_and_drop_private_diagnostics() -> anyhow::Result<()> {
        let messages = vec![
            json!({"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"abc","name":"read"}}),
            json!({"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{}"}}),
            json!({"type":"message_stop"}),
        ];
        let deltas = decode(Protocol::Messages, messages).await?;
        assert_eq!(
            deltas[0].tool_calls.as_ref().unwrap()[0].id.as_deref(),
            Some("abc")
        );
        assert_eq!(
            deltas[1].tool_calls.as_ref().unwrap()[0]
                .function
                .as_ref()
                .unwrap()
                .arguments
                .as_deref(),
            Some("{}")
        );
        let call = json!({"type":"response.output_item.done","output_index":1,"item":{"type":"function_call","name":"read","call_id":"c","arguments":"{}"}});
        assert!(
            decode(Protocol::Responses, vec![call.clone()])
                .await
                .is_err()
        );
        let deltas = decode(
            Protocol::Responses,
            vec![call, json!({"type":"response.completed"})],
        )
        .await?;
        assert_eq!(
            deltas[0].tool_calls.as_ref().unwrap()[0].id.as_deref(),
            Some("c")
        );
        let g = json!({"candidates":[{"content":{"parts":[{"text":"private","thought":true},{"text":"ok"},{"functionCall":{"name":"read","args":{}},"thoughtSignature":"s"}]},"finishReason":"STOP"}]});
        let deltas = decode(Protocol::Google, vec![g]).await?;
        assert_eq!(deltas[0].content.as_deref(), Some("ok"));
        assert!(
            deltas[0].tool_calls.as_ref().unwrap()[0]
                .extra_content
                .is_some()
        );
        let truncated = json!({"choices":[{"finish_reason":"length","delta":{}}]});
        assert!(decode(Protocol::Chat, vec![truncated]).await.is_err());
        let truncated = json!({"type":"message_delta","delta":{"stop_reason":"max_tokens"}});
        assert!(
            decode(
                Protocol::Messages,
                vec![truncated, json!({"type":"message_stop"})]
            )
            .await
            .is_err()
        );
        let error = decode(
            Protocol::Chat,
            vec![json!({"error":{"message":"private diagnostic"}})],
        )
        .await
        .unwrap_err();
        assert!(!error.to_string().contains("private"));
        Ok(())
    }
}
