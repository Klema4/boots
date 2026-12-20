use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    pub listen: String,
    pub data_dir: PathBuf,
    pub jwt_secret: String,
    pub connector_secret: Option<String>,
    pub google_oauth_client_id: Option<String>,
    pub google_oauth_client_secret: Option<String>,
    pub openrouter_api_key: Option<String>,
    pub default_chat_model: String,
    /// MVP: auto-approve pairing requests (set false in production).
    pub pairing_auto_approve: bool,
    pub public_url: Option<String>,
    pub setup_complete: bool,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let data_dir = std::env::var("BOOTS_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("./data"));

        let jwt_secret = std::env::var("BOOTS_JWT_SECRET")
            .unwrap_or_else(|_| "dev-only-change-me".to_string());
        let connector_secret = std::env::var("BOOTS_CONNECTOR_KEY")
            .ok()
            .filter(|v| !v.trim().is_empty());
        let google_oauth_client_id = std::env::var("GOOGLE_OAUTH_CLIENT_ID")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let google_oauth_client_secret = std::env::var("GOOGLE_OAUTH_CLIENT_SECRET")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());

        let openrouter_api_key = std::env::var("OPENROUTER_API_KEY").ok();
        if openrouter_api_key.is_some() {
            tracing::info!("OPENROUTER_API_KEY set — live chat enabled");
        } else {
            tracing::warn!("OPENROUTER_API_KEY unset — using mock streamed replies");
        }

        Ok(Self {
            listen: std::env::var("BOOTS_LISTEN").unwrap_or_else(|_| "127.0.0.1:8080".into()),
            data_dir,
            jwt_secret,
            connector_secret,
            google_oauth_client_id,
            google_oauth_client_secret,
            openrouter_api_key,
            default_chat_model: std::env::var("BOOTS_DEFAULT_MODEL")
                .unwrap_or_else(|_| "openai/gpt-4o-mini".into()),
            pairing_auto_approve: std::env::var("BOOTS_PAIRING_AUTO_APPROVE")
                .map(|v| v != "0" && v != "false")
                .unwrap_or(true),
            public_url: std::env::var("BOOTS_PUBLIC_URL").ok(),
            setup_complete: std::env::var("BOOTS_SETUP_COMPLETE")
                .map(|v| v == "1" || v == "true")
                .unwrap_or(false),
        })
    }

    pub fn database_url(&self) -> String {
        let db_path = self.data_dir.join("boots.db");
        if let Some(parent) = db_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        format!("sqlite:{}?mode=rwc", db_path.display())
    }
}