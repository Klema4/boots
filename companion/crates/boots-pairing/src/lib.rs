use boots_client::{BootsClient, auth::normalize_server_url};
use boots_credentials::{CredentialStore, StoredCredentials};
use chrono::Utc;

pub async fn pair_with_code(base_url: &str, code: &str) -> anyhow::Result<StoredCredentials> {
    let normalized = normalize_server_url(base_url).map_err(anyhow::Error::msg)?;
    let client = BootsClient::new(&normalized);
    let complete = client.pairing_complete(code).await?;
    save_paired(&normalized, complete.device_token)
}

pub fn save_paired(base_url: &str, device_token: String) -> anyhow::Result<StoredCredentials> {
    let normalized = normalize_server_url(base_url).map_err(anyhow::Error::msg)?;
    let creds = StoredCredentials {
        base_url: normalized,
        device_token,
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