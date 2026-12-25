use boots_client::BootsClient;
use boots_credentials::{CredentialStore, StoredCredentials};
use chrono::Utc;

pub async fn pair_with_code(base_url: &str, code: &str) -> anyhow::Result<StoredCredentials> {
    let client = BootsClient::new(base_url);
    let complete = client.pairing_complete(code).await?;
    let creds = StoredCredentials {
        base_url: base_url.trim_end_matches('/').to_string(),
        device_token: complete.device_token,
        paired_at: Utc::now().to_rfc3339(),
    };
    CredentialStore::open().save(&creds)?;
    Ok(creds)
}

pub fn load_paired() -> anyhow::Result<Option<StoredCredentials>> {
    CredentialStore::open().load()
}

pub fn clear_paired() -> anyhow::Result<()> {
    CredentialStore::open().clear()
}

pub fn pairing_hint(base_url: &str, code: &str) -> String {
    format!(
        "Open Boots Companion, enter {base_url} and pairing code {code}"
    )
}