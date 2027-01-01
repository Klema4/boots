//! The format of the tables in `catalog/*.toml`.

use anyhow::{Context, bail, ensure};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

use crate::connectors::ConnectorCatalogEntry;

#[derive(Debug, PartialEq)]
pub enum Auth {
    None,
    Bearer,
    Header(String),
    OptionalHeader(String),
    /// `Authorization: <word> <token>`, or `<word><token>` when the word ends with `=`.
    Prefix(String),
    Query(String),
    OptionalQuery(String),
    /// Username from the connector and the token as password.
    Basic,
    /// The token as username with a fixed password.
    BasicToken(String),
}

impl Auth {
    pub fn required(&self) -> bool {
        !matches!(self, Self::None | Self::OptionalHeader(_) | Self::OptionalQuery(_))
    }

    fn parse(raw: &str) -> anyhow::Result<Self> {
        let (kind, detail) = raw.split_once(':').unwrap_or((raw, ""));
        let detail = detail.to_owned();
        Ok(match kind {
            "none" => Self::None,
            "bearer" => Self::Bearer,
            "basic" => Self::Basic,
            "basic_token" => Self::BasicToken(detail),
            _ if detail.is_empty() => bail!("auth '{raw}' needs a name"),
            "header" => Self::Header(detail),
            "optional_header" => Self::OptionalHeader(detail),
            "prefix" => Self::Prefix(detail),
            "query" => Self::Query(detail),
            "optional_query" => Self::OptionalQuery(detail),
            other => bail!("unknown auth '{other}'"),
        })
    }
}

#[derive(Debug, PartialEq)]
pub enum Second {
    Header(String),
    /// Replaces the main token for tools marked with `use_second`.
    Tool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BaseUrl {
    #[default]
    Fixed,
    Optional,
    Required,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BodyKind {
    #[default]
    Json,
    Form,
}

#[derive(Debug)]
pub struct Connector {
    pub id: String,
    pub name: String,
    pub base: Option<String>,
    pub base_url: BaseUrl,
    pub auth: Auth,
    pub auth_default: Option<String>,
    pub second: Option<Second>,
    pub second_label: Option<String>,
    pub headers: BTreeMap<String, String>,
    pub verify: Option<String>,
    pub account: Option<String>,
    pub tools: Vec<Tool>,
    raw: RawConnector,
}

#[derive(Debug)]
pub struct Tool {
    pub name: String,
    pub description: String,
    pub method: Method,
    pub path: String,
    pub is_write: bool,
    pub use_second: bool,
    pub body: BodyKind,
    pub params: Vec<Param>,
    pub fixed: BTreeMap<String, Value>,
    pub headers: BTreeMap<String, String>,
    pick: Option<String>,
    fields: Vec<String>,
    max: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    /// Query string for reads, body for writes.
    Payload,
    Path,
    Both,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Text,
    PathList,
    GoModule,
    Number,
    Integer(Option<(i64, i64, i64)>),
    Bool,
    List,
    Object,
    Choice(Vec<String>),
}

#[derive(Debug)]
pub struct Param {
    pub name: String,
    pub wire: String,
    pub kind: Kind,
    pub place: Place,
    required: bool,
    description: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    connector: Vec<RawConnector>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConnector {
    id: String,
    name: String,
    category: String,
    description: String,
    accent: String,
    docs: String,
    tags: Vec<String>,
    base: Option<String>,
    #[serde(default)]
    base_url: BaseUrl,
    base_label: Option<String>,
    base_example: Option<String>,
    auth: Option<String>,
    auth_default: Option<String>,
    second: Option<String>,
    second_label: Option<String>,
    username_label: Option<String>,
    username_placeholder: Option<String>,
    token_label: Option<String>,
    token_placeholder: Option<String>,
    hint: Option<String>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    verify: Option<String>,
    account: Option<String>,
    tool: Vec<RawTool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTool {
    name: String,
    description: String,
    get: Option<String>,
    post: Option<String>,
    put: Option<String>,
    patch: Option<String>,
    delete: Option<String>,
    /// A POST that only searches, or a GET that changes something.
    #[serde(default)]
    read_only: bool,
    #[serde(default)]
    write: bool,
    #[serde(default)]
    use_second: bool,
    #[serde(default)]
    body: BodyKind,
    #[serde(default)]
    params: Vec<String>,
    #[serde(default)]
    fixed: BTreeMap<String, Value>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    pick: Option<String>,
    #[serde(default)]
    fields: Vec<String>,
    max: Option<usize>,
}

pub fn parse(raw: &str) -> anyhow::Result<Vec<Connector>> {
    let file: File = toml::from_str(raw)?;
    file.connector
        .into_iter()
        .map(|c| {
            let id = c.id.clone();
            Connector::build(c).with_context(|| format!("connector '{id}'"))
        })
        .collect()
}

impl Connector {
    fn build(raw: RawConnector) -> anyhow::Result<Self> {
        let auth = Auth::parse(raw.auth.as_deref().unwrap_or("none"))?;
        ensure!(
            raw.base.is_some() || raw.base_url == BaseUrl::Required,
            "a base is required"
        );
        let second = match raw.second.as_deref() {
            None => None,
            Some("tool") => Some(Second::Tool),
            Some(other) => Some(Second::Header(
                other.strip_prefix("header:").context("unknown second key")?.to_owned(),
            )),
        };
        let tools = raw
            .tool
            .iter()
            .map(|t| Tool::build(t).with_context(|| format!("tool '{}'", t.name)))
            .collect::<anyhow::Result<Vec<_>>>()?;
        Ok(Self {
            id: raw.id.clone(),
            name: raw.name.clone(),
            base: raw.base.clone(),
            base_url: raw.base_url,
            auth,
            auth_default: raw.auth_default.clone(),
            second,
            second_label: raw.second_label.clone(),
            headers: raw.headers.clone(),
            verify: raw.verify.clone(),
            account: raw.account.clone(),
            tools,
            raw,
        })
    }

    pub fn entry(&self) -> ConnectorCatalogEntry {
        let raw = &self.raw;
        let required = self.auth.required();
        let public = self.auth == Auth::None;
        // Tool descriptions are written for the model. Their first sentence also reads well in the UI.
        let list = |write: bool| -> Vec<String> {
            self.tools
                .iter()
                .filter(|t| t.is_write == write)
                .map(|t| {
                    let text = t.description.split_once(". ").map_or(&*t.description, |s| s.0);
                    text.trim_end_matches('.').to_owned()
                })
                .collect()
        };
        let writes = list(true);
        let mut tags = raw.tags.clone();
        if !required {
            tags.extend(["public".into(), "no-auth".into()]);
        }
        if self.base_url == BaseUrl::Required {
            tags.push("self-hosted".into());
        }
        ConnectorCatalogEntry {
            id: raw.id.clone(),
            name: raw.name.clone(),
            category: raw.category.clone(),
            description: raw.description.clone(),
            accent_hex: raw.accent.clone(),
            auth_methods: vec![if public { "none" } else { "token" }.into()],
            supports_write: !writes.is_empty(),
            requires_token: required,
            token_label: raw.token_label.clone().unwrap_or_else(|| {
                if public { "Not required" } else { "API key or token" }.into()
            }),
            token_placeholder: raw.token_placeholder.clone().unwrap_or_else(|| {
                if public { "No API key needed" } else { "Paste key…" }.into()
            }),
            requires_base_url: self.base_url == BaseUrl::Required,
            optional_base_url: self.base_url == BaseUrl::Optional,
            base_url_label: raw.base_label.clone(),
            base_url_placeholder: raw.base_example.clone(),
            default_base_url: raw.base.clone().filter(|_| self.base_url == BaseUrl::Optional),
            requires_username: self.auth == Auth::Basic,
            username_label: raw.username_label.clone(),
            username_placeholder: raw.username_placeholder.clone(),
            requires_secondary_secret: self.second.is_some(),
            secondary_secret_label: raw.second_label.clone(),
            setup_hint: raw.hint.clone().unwrap_or_else(|| {
                "Public API. Click Connect & verify, no key required.".into()
            }),
            capabilities: list(false),
            write_capabilities: writes,
            tags,
            docs_url: Some(raw.docs.clone()),
            ..Default::default()
        }
    }
}

impl Tool {
    fn build(raw: &RawTool) -> anyhow::Result<Self> {
        let mut routes = [
            (Method::GET, &raw.get),
            (Method::POST, &raw.post),
            (Method::PUT, &raw.put),
            (Method::PATCH, &raw.patch),
            (Method::DELETE, &raw.delete),
        ]
        .into_iter()
        .filter_map(|(method, path)| Some((method, path.clone()?)));
        let (method, path) = routes.next().context("a method and path are required")?;
        ensure!(routes.next().is_none(), "only one method is allowed");
        drop(routes);

        let params = raw
            .params
            .iter()
            .map(|p| Param::parse(p).with_context(|| format!("parameter '{p}'")))
            .collect::<anyhow::Result<Vec<_>>>()?;
        for param in &params {
            let in_path = path.contains(&format!("{{{}}}", param.name));
            ensure!(
                in_path == matches!(param.place, Place::Path | Place::Both),
                "'{}' does not match the path",
                param.name
            );
            ensure!(!in_path || param.required, "'{}' must be required", param.name);
        }
        let placeholders = path.matches('{').count() - path.matches("{txn}").count();
        ensure!(
            placeholders == params.iter().filter(|p| p.place != Place::Payload).count(),
            "unfilled path placeholder"
        );
        let is_write = raw.write || (method != Method::GET && !raw.read_only);
        Ok(Self {
            name: raw.name.clone(),
            description: raw.description.clone(),
            method,
            path,
            is_write,
            use_second: raw.use_second,
            body: raw.body,
            params,
            fixed: raw.fixed.clone(),
            headers: raw.headers.clone(),
            pick: raw.pick.clone(),
            fields: raw.fields.clone(),
            max: raw.max,
        })
    }

    pub fn sends_body(&self) -> bool {
        matches!(self.method, Method::POST | Method::PUT | Method::PATCH)
    }

    pub fn schema(&self) -> Value {
        let properties: Map<String, Value> = self
            .params
            .iter()
            .map(|p| (p.name.clone(), p.schema()))
            .collect();
        let required: Vec<_> = self.params.iter().filter(|p| p.required).map(|p| &p.name).collect();
        json!({ "type": "object", "properties": properties, "required": required })
    }

    /// Keeps only the useful part of a response, so results stay cheap and are not cut mid-way.
    pub fn shape(&self, value: Value) -> Value {
        // An error can arrive with HTTP 200 and another shape. Show it instead of hiding it.
        let picked = match self.pick.as_deref().map(|p| value.pointer(p)) {
            Some(Some(found)) if !found.is_null() => found.clone(),
            _ => value,
        };
        let limit = self.max.unwrap_or(usize::MAX);
        match picked {
            Value::Array(items) => items.into_iter().take(limit).map(|v| self.project(v)).collect(),
            other => {
                let mut result = self.project(other);
                if let Some(map) = result.as_object_mut() {
                    for list in map.values_mut().filter_map(Value::as_array_mut) {
                        list.truncate(limit);
                    }
                }
                result
            }
        }
    }

    fn project(&self, value: Value) -> Value {
        if self.fields.is_empty() || !value.is_object() {
            return value;
        }
        let out: Map<String, Value> = self
            .fields
            .iter()
            .filter_map(|path| {
                let found = path.split('.').try_fold(&value, |v, key| match v {
                    Value::Array(items) => items.get(key.parse::<usize>().ok()?),
                    other => other.get(key),
                })?;
                (!found.is_null()).then(|| (path.clone(), found.clone()))
            })
            .collect();
        if out.is_empty() { value } else { Value::Object(out) }
    }
}

impl Param {
    /// `name[!] type[@path|@both] [=wire] : description`, where `!` marks a required value.
    fn parse(raw: &str) -> anyhow::Result<Self> {
        let (head, description) = raw.split_once(" : ").context("missing description")?;
        let mut words = head.split_whitespace();
        let name = words.next().context("missing name")?;
        let kind = words.next().context("missing type")?;
        let wire = words.next().map(|w| w.strip_prefix('=').context("expected =wire")).transpose()?;
        ensure!(words.next().is_none(), "unexpected text");

        let (name, required) = match name.strip_suffix('!') {
            Some(name) => (name, true),
            None => (name, false),
        };
        let (kind, place) = match kind.split_once('@') {
            Some((kind, "path")) => (kind, Place::Path),
            Some((kind, "both")) => (kind, Place::Both),
            Some(_) => bail!("unknown place"),
            None if matches!(kind, "path" | "pathlist" | "goproxy") => (kind, Place::Path),
            None => (kind, Place::Payload),
        };
        let kind = match kind.split_once('(') {
            Some((name, rest)) => {
                let items = rest.strip_suffix(')').context("missing )")?.split(',');
                match name {
                    "enum" => Kind::Choice(items.map(str::to_owned).collect()),
                    "int" => {
                        let n = items.map(str::parse).collect::<Result<Vec<i64>, _>>()?;
                        let [default, min, max] = n[..] else { bail!("expected default,min,max") };
                        ensure!(min <= default && default <= max, "default is out of range");
                        Kind::Integer(Some((default, min, max)))
                    }
                    _ => bail!("unknown type"),
                }
            }
            None => match kind {
                "string" | "path" => Kind::Text,
                "pathlist" => Kind::PathList,
                "goproxy" => Kind::GoModule,
                "number" => Kind::Number,
                "int" => Kind::Integer(None),
                "bool" => Kind::Bool,
                "list" => Kind::List,
                "object" => Kind::Object,
                _ => bail!("unknown type"),
            },
        };
        Ok(Self {
            name: name.to_owned(),
            wire: wire.unwrap_or(name).to_owned(),
            kind,
            place,
            required,
            description: description.trim().to_owned(),
        })
    }

    fn schema(&self) -> Value {
        let mut schema = match &self.kind {
            Kind::Text | Kind::PathList | Kind::GoModule => json!({ "type": "string" }),
            Kind::Number => json!({ "type": "number" }),
            Kind::Integer(None) => json!({ "type": "integer" }),
            Kind::Integer(Some((default, min, max))) => {
                json!({ "type": "integer", "default": default, "minimum": min, "maximum": max })
            }
            Kind::Bool => json!({ "type": "boolean" }),
            Kind::List => json!({ "type": "array", "items": { "type": "string" } }),
            Kind::Object => json!({ "type": "object" }),
            Kind::Choice(options) => json!({ "type": "string", "enum": options }),
        };
        schema["description"] = json!(self.description);
        schema
    }

    /// Reads and checks one argument. Models often send numbers as text and the other way round.
    pub fn read(&self, args: &Value) -> anyhow::Result<Option<Value>> {
        let given = args.get(&self.name).filter(|v| match v {
            Value::Null => false,
            Value::String(s) => !s.trim().is_empty(),
            Value::Array(items) => !items.is_empty(),
            _ => true,
        });
        let Some(value) = given else {
            if let Kind::Integer(Some((default, ..))) = self.kind {
                return Ok(Some(json!(default)));
            }
            ensure!(!self.required, "missing required argument '{}'", self.name);
            return Ok(None);
        };
        let text = value.as_str().map(str::trim);
        let checked = match &self.kind {
            Kind::Text | Kind::PathList | Kind::GoModule => match value {
                Value::String(s) => Some(json!(s.trim())),
                Value::Number(n) => Some(json!(n.to_string())),
                _ => None,
            },
            Kind::Number => value.as_f64().or_else(|| text?.parse().ok()).map(|n| json!(n)),
            Kind::Integer(range) => value
                .as_i64()
                .or_else(|| value.as_f64().filter(|n| n.fract() == 0.).map(|n| n as i64))
                .or_else(|| text?.parse().ok())
                .map(|n| match range {
                    Some((_, min, max)) => json!(n.clamp(*min, *max)),
                    None => json!(n),
                }),
            Kind::Bool => value.as_bool().or_else(|| text?.parse().ok()).map(|b| json!(b)),
            Kind::List => match value {
                Value::Array(items) if items.iter().all(Value::is_string) => Some(value.clone()),
                Value::String(s) => Some(json!([s.trim()])),
                _ => None,
            },
            Kind::Object => value.is_object().then(|| value.clone()),
            Kind::Choice(options) => {
                let text = text.map(str::to_owned).unwrap_or_else(|| value.to_string());
                options.iter().find(|o| o.eq_ignore_ascii_case(&text)).map(|o| json!(o))
            }
        };
        match (checked, &self.kind) {
            (Some(value), _) => Ok(Some(value)),
            (None, Kind::Choice(options)) => {
                bail!("'{}' must be one of: {}", self.name, options.join(", "))
            }
            _ => bail!("argument '{}' has the wrong type", self.name),
        }
    }
}
