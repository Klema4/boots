use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredCredentials {
    pub base_url: String,
    pub device_token: String,
    pub paired_at: String,
}

pub struct CredentialStore {
    path: PathBuf,
}

impl CredentialStore {
    pub fn default_path() -> PathBuf {
        config_dir().join("credentials.json")
    }

    pub fn open() -> Self {
        Self {
            path: Self::default_path(),
        }
    }

    pub fn load(&self) -> anyhow::Result<Option<StoredCredentials>> {
        if !self.path.exists() {
            return Ok(None);
        }
        let data = fs::read_to_string(&self.path)?;
        Ok(Some(serde_json::from_str(&data)?))
    }

    pub fn save(&self, creds: &StoredCredentials) -> anyhow::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(creds)?;
        fs::write(&self.path, json)?;
        // The token signs in without a password, so other users of this computer must not read it.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }

    pub fn clear(&self) -> anyhow::Result<()> {
        if self.path.exists() {
            fs::remove_file(&self.path)?;
        }
        Ok(())
    }

    /// OS keychain integration is planned; file store for dev/MVP.
    pub fn backend_name() -> &'static str {
        "file"
    }
}

/// The folder with the settings of the desktop app.
pub fn config_dir() -> PathBuf {
    // Windows has no HOME. Without this the files would land next to the program.
    #[cfg(windows)]
    if let Some(data) = std::env::var_os("APPDATA") {
        return PathBuf::from(data).join("boots");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".config").join("boots");
    }
    PathBuf::from("./data")
}