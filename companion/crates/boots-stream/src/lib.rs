pub mod vault;
use serde::Deserialize;

/// Display metadata only. Tool arguments and response payloads stay out of chat history.
#[derive(Debug, Clone, serde::Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolResult {
    pub connector: String,
    pub tool: String,
    pub summary: String,
    pub ok: bool,
}

pub const MAX_DIALOGUE_ROUNDS: u64 = 12;

#[derive(Debug, Clone, Deserialize)]
pub struct StreamEvent {
    pub dialogue: Option<Dialogue>,
    pub question: Option<Question>,
    #[serde(rename = "type")]
    pub event_type: String,
    pub text: Option<String>,
    pub computer_jpeg: Option<String>,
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
#[derive(Debug, Clone, Deserialize, serde::Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub question: String,
    pub options: Vec<String>,
    pub multiple: bool,
}

impl Question {
    pub fn parse(json: &str) -> Option<Self> {
        let mut q: Self = serde_json::from_str(json).ok()?;
        q.question = q.question.trim().to_owned();
        if !(1..=300).contains(&q.question.chars().count()) || !(2..=6).contains(&q.options.len()) {
            return None;
        }
        let mut seen = std::collections::HashSet::new();
        for label in &mut q.options {
            *label = label.trim().to_owned();
            if !(1..=90).contains(&label.chars().count())
                || label.chars().any(char::is_control)
                || !seen.insert(label.to_lowercase())
            {
                return None;
            }
        }
        Some(q)
    }
}

#[test]
fn question_validation() {
    assert!(
        Question::parse(r#"{"question":"Kdy?","options":["Dnes","Zítra"],"multiple":false}"#)
            .is_some()
    );
    for options in [
        r#"["A"," a "]"#,
        r#"["A"]"#,
        r#"["A"," "]"#,
        r#"["A","B\nC"]"#,
    ] {
        assert!(
            Question::parse(&format!(
                r#"{{"question":"Q","options":{options},"multiple":true}}"#
            ))
            .is_none()
        );
    }
}

#[derive(Clone, Debug, Deserialize, serde::Serialize, PartialEq, Eq)]
pub struct RoutineTrigger {
    pub run_id: i64,
    pub title: String,
    pub started_at: i64,
    pub failed: bool,
}

/// The socket carries invalidations only. Reads still go through the authorized API.
#[derive(Clone, Debug, Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LiveEvent {
    Sync,
    Providers,
    Bots,
    Members,
    Routines,
    Chat {
        bot_id: String,
        session_id: String,
        deleted: bool,
    },
}

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub struct Dialogue {
    pub sender: String,
    pub recipient: String,
    pub recipient_id: String,
    pub message: String,
    pub reply: Option<String>,
    pub sent_at: i64,
    /// Alternating messages after the first pair, starting with the sender.
    #[serde(default)]
    pub followups: Vec<String>,
    #[serde(default)]
    pub interrupted: bool,
}

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub struct BotExchange {
    pub dialogue: Option<Dialogue>,
    pub route: String,
    pub summary: String,
    pub ok: bool,
}

impl Dialogue {
    pub fn messages(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.message.as_str())
            .chain(self.reply.as_deref())
            .chain(self.followups.iter().map(String::as_str))
    }
}

impl BotExchange {
    /// Older rows stored only the human-readable tool activity.
    pub fn transcript(&self, created_at: i64) -> Option<Dialogue> {
        if let Some(dialogue) = &self.dialogue {
            return Some(dialogue.clone());
        }
        let (sender, recipient) = self.route.split_once(" → ")?;
        let (message, reply) = self
            .summary
            .strip_prefix("Message\n")?
            .split_once("\n\nReply\n")?;
        if recipient.contains(" → ") || reply.contains("\n\nReply\n") {
            return None;
        }
        Some(Dialogue {
            sender: sender.into(),
            recipient: recipient.into(),
            recipient_id: String::new(),
            message: message.into(),
            reply: self.ok.then(|| reply.to_owned()),
            sent_at: created_at,
            followups: Vec::new(),
            interrupted: false,
        })
    }
}

#[test]
fn legacy_exchange_keeps_multiline_messages() {
    let exchange: BotExchange = serde_json::from_value(serde_json::json!({
        "route":"Anna → Petr","summary":"Message\nAhoj!\nJaký čaj?\n\nReply\nZelený.","ok":true
    }))
    .unwrap();
    let d = exchange.transcript(123).unwrap();
    assert_eq!(d.message, "Ahoj!\nJaký čaj?");
    assert_eq!(d.reply.as_deref(), Some("Zelený."));
    assert_eq!(d.sent_at, 123);
}

pub mod providers;
