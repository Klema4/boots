use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct StreamEvent {
    pub question: Option<Question>,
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
