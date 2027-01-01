//! Identifiers, tokens and time.

use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Time-ordered entity IDs (UUID version 7).
pub fn new_entity_id() -> Uuid {
    Uuid::now_v7()
}

/// Unguessable tokens (OAuth state, JWT ids, continuation tokens). Unlike version 7, these
/// do not contain the creation time.
pub fn new_opaque_token() -> Uuid {
    Uuid::new_v4()
}

pub fn now_unix() -> i64 {
    Utc::now().timestamp()
}

pub fn unix_to_rfc3339(ts: i64) -> String {
    DateTime::from_timestamp(ts, 0)
        .unwrap_or_else(Utc::now)
        .to_rfc3339()
}

pub fn parse_entity_id(text: &str) -> anyhow::Result<Uuid> {
    let id = Uuid::parse_str(text)?;
    if id.get_version_num() != 7 {
        anyhow::bail!("expected UUID version 7");
    }
    Ok(id)
}

pub fn entity_id_to_string(bytes: &[u8]) -> anyhow::Result<String> {
    let arr: [u8; 16] = bytes
        .try_into()
        .map_err(|_| anyhow::anyhow!("invalid id length"))?;
    Ok(Uuid::from_bytes(arr).to_string())
}

pub fn entity_id_bytes(id: &Uuid) -> [u8; 16] {
    *id.as_bytes()
}