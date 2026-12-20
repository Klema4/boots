use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct StreamEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    pub text: Option<String>,
    pub message: Option<String>,
    pub continuation_token: Option<String>,
    pub connector: Option<String>,
    pub tool: Option<String>,
    pub summary: Option<String>,
    pub ok: Option<bool>,
}

pub fn parse_ndjson_line(line: &str) -> Option<StreamEvent> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    serde_json::from_str(line).ok()
}