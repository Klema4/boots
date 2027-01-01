//! `boots-server setup` and pairing codes in the terminal.

use anyhow::Context;
use crate::config::Config;
use crate::db;
use crate::ids::{entity_id_bytes, new_entity_id, now_unix};
use crate::model_settings::{GlobalModelSettings, save_global};
use crate::models::{ModelRegistry, ModelRole};
use inquire::{Confirm, Password, Text};
use rand::Rng;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct SetupOptions {
    pub env_file: PathBuf,
    pub data_dir: PathBuf,
    pub non_interactive: bool,
    pub public_url: Option<String>,
    pub openrouter_key: Option<String>,
    pub admin_email: Option<String>,
}

impl Default for SetupOptions {
    fn default() -> Self {
        Self {
            env_file: default_env_file(),
            data_dir: PathBuf::from("./data"),
            non_interactive: false,
            public_url: None,
            openrouter_key: None,
            admin_email: None,
        }
    }
}

fn default_env_file() -> PathBuf {
    if Path::new("/etc/boots/secrets.env").parent().is_some_and(|p| p.exists() || cfg!(unix)) {
        if std::env::var("BOOTS_USE_LOCAL_DATA").is_ok() {
            return PathBuf::from("./data/secrets.env");
        }
    }
    if Path::new("/etc/boots").exists() || std::env::var("USER").as_deref() == Ok("root") {
        return PathBuf::from("/etc/boots/secrets.env");
    }
    PathBuf::from("./data/secrets.env")
}

pub async fn run_setup(opts: SetupOptions) -> anyhow::Result<()> {
    println!();
    println!("  Boots — first-time server setup");
    println!("  =================================");
    println!();

    let public_url = if opts.non_interactive {
        opts.public_url
            .clone()
            .context("BOOTS_PUBLIC_URL required in non-interactive mode")?
    } else {
        let default_url = opts
            .public_url
            .as_deref()
            .unwrap_or("https://bot.example.com");
        Text::new("Public server URL (for desktop pairing):")
            .with_default(default_url)
            .prompt()
            .context("public URL")?
    };

    let openrouter_key = if opts.non_interactive {
        opts.openrouter_key.clone()
    } else {
        let key = Password::new("OpenRouter API key (optional if users connect their own providers):")
            .without_confirmation()
            .prompt_skippable()
            .context("openrouter key")?;
        key.filter(|k| !k.is_empty())
    };

    let admin_email = if opts.non_interactive {
        opts.admin_email.clone()
    } else {
        Text::new("Admin email (optional, stored as a comment in config):")
            .prompt_skippable()
            .context("admin email")?
    };

    let registry = ModelRegistry::load(None)?;
    let default_chat = registry.get(ModelRole::Chat);

    let (use_one_model, chat_model, configure_advanced) = if opts.non_interactive {
        (true, default_chat.clone(), false)
    } else {
        let one = Confirm::new("Use one model for everything (chat, memory, sub-agents)?")
            .with_default(true)
            .prompt()?;
        let chat = Text::new("Global default chat model:")
            .with_default(&default_chat)
            .prompt()?;
        let advanced = if one {
            false
        } else {
            Confirm::new("Configure advanced role models now? (or edit config/models.toml later)")
                .with_default(false)
                .prompt()?
        };
        (one, chat, advanced)
    };

    let jwt_secret = generate_secret(48);
    let data_dir = opts.data_dir.clone();

    write_secrets_file(
        &opts.env_file,
        &data_dir,
        &public_url,
        &jwt_secret,
        openrouter_key.as_deref(),
        admin_email.as_deref(),
    )?;

    load_env_file(&opts.env_file);

    let config = Config::from_env()?;
    let pool = db::init_pool(&config).await?;
    db::run_migrations(&pool).await?;

    let mut global = GlobalModelSettings {
        allowed_models: crate::model_settings::load_global(&pool).await?.allowed_models,
        chat_model: Some(chat_model.clone()),
        sub_agent_model: Some(registry.get(ModelRole::Decision)),
        use_one_model_for_all: use_one_model,
        roles: registry.active_map(),
    };
    if use_one_model {
        for role in ModelRole::ALL {
            global.roles.insert(role.as_str().into(), chat_model.clone());
        }
        global.sub_agent_model = Some(chat_model.clone());
    } else if configure_advanced {
        let sub = Text::new("Global sub-agent model:")
            .with_default(&registry.get(ModelRole::Decision))
            .prompt()?;
        global.sub_agent_model = Some(sub);
    }
    save_global(&pool, &global).await?;

    let (code, expires_at) = create_bootstrap_pairing(&pool).await?;

    println!();
    println!("  ✓ Config saved: {}", opts.env_file.display());
    println!("  ✓ Data: {}", data_dir.display());
    println!();
    println!("  --- Pair Boots Companion (desktop) ---");
    println!();
    println!("  Open the Boots Companion app and enter:");
    println!("    Server:  {public_url}");
    println!("    Code:    {code}");
    println!();
    println!("  (Code expires: {expires_at})");
    println!();
    println!("  URL after TLS: {public_url}");
    println!();

    if !opts.non_interactive
        && Confirm::new("Show local health check hint (/health)?")
            .with_default(true)
            .prompt()?
    {
        health_check_hint(&config.listen);
    } else if opts.non_interactive {
        health_check_hint(&config.listen);
    }

    println!("  Next: run `boots-server` or `docker compose up -d`.");
    println!();

    Ok(())
}

fn health_check_hint(listen: &str) {
    println!("  Health check: curl -fsS http://{listen}/health");
    println!("  (Server must be running — Docker: docker compose up -d)");
}

fn generate_secret(len: usize) -> String {
    rand::thread_rng()
        .sample_iter(&rand::distributions::Alphanumeric)
        .take(len)
        .map(char::from)
        .collect()
}

fn write_secrets_file(
    path: &Path,
    data_dir: &Path,
    public_url: &str,
    jwt_secret: &str,
    openrouter_key: Option<&str>,
    admin_email: Option<&str>,
) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir_all(data_dir)?;

    let mut file = fs::File::create(path)?;
    writeln!(file, "# Generated by boots-server setup — do not commit")?;
    writeln!(file, "BOOTS_DATA_DIR={}", data_dir.display())?;
    writeln!(file, "BOOTS_LISTEN=127.0.0.1:8080")?;
    writeln!(file, "BOOTS_JWT_SECRET={jwt_secret}")?;
    writeln!(file, "BOOTS_PUBLIC_URL={public_url}")?;
    writeln!(file, "BOOTS_SETUP_COMPLETE=1")?;
    writeln!(file, "BOOTS_ALLOW_REGISTRATION=false")?;
    writeln!(file, "# BOOTS_JOIN_PASSWORD=use-a-random-password")?;
    if let Some(email) = admin_email {
        writeln!(file, "# BOOTS_ADMIN_EMAIL={email}")?;
    }
    if let Some(key) = openrouter_key {
        writeln!(file, "OPENROUTER_API_KEY={key}")?;
    } else {
        writeln!(file, "# OPENROUTER_API_KEY=")?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.sync_all()?;
        drop(file);
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

pub fn load_env_file(path: &Path) {
    if !path.exists() {
        return;
    }
    if let Ok(content) = fs::read_to_string(path) {
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                if std::env::var(k).is_err() {
                    // ponytail: env mutation at startup only (Rust 2024 set_var is unsafe)
                    unsafe { std::env::set_var(k, v) };
                }
            }
        }
    }
}

pub fn ensure_config_loaded() {
    if std::env::var("BOOTS_ENV_FILE")
        .ok()
        .map(PathBuf::from)
        .is_some_and(|p| {
            load_env_file(&p);
            true
        })
    {
        return;
    }
    for path in [
        PathBuf::from("/etc/boots/secrets.env"),
        PathBuf::from("./data/secrets.env"),
    ] {
        if path.exists() {
            load_env_file(&path);
            return;
        }
    }
}

/// Signs a device in to the oldest admin account, so nobody has to look up its ID.
pub async fn print_pairing(pool: &sqlx::SqlitePool, public_url: Option<&str>) -> anyhow::Result<()> {
    let admin: Vec<u8> =
        sqlx::query_scalar("SELECT id FROM principals WHERE is_admin ORDER BY created_at LIMIT 1")
            .fetch_optional(pool)
            .await?
            .context("No admin account yet. Run boots-server setup first.")?;
    let (code, _) = crate::routes::pairing::issue(pool, Some(&admin)).await?;
    let server = public_url.unwrap_or("http://127.0.0.1:8080");
    let link = pairing_link(server, &code);
    println!();
    if let Ok(qr) = qrcode::QrCode::with_error_correction_level(&link, qrcode::EcLevel::L) {
        // The colors are set, because phones cannot read a QR code that a dark terminal inverts.
        let image = qr.render::<qrcode::render::unicode::Dense1x2>().build();
        for line in image.lines() {
            println!("  \x1b[30;107m{line}\x1b[0m");
        }
        println!();
        println!("  Phone:    scan the code with the camera");
    }
    println!("  Desktop:  enter these two");
    println!("    Server  {server}");
    println!("    Code    {code}");
    println!();
    println!("  The code works once and expires in 15 minutes. It gives full access, so keep it private.");
    println!();
    Ok(())
}

fn pairing_link(server: &str, code: &str) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("server", server)
        .append_pair("code", code)
        .finish();
    format!("boots://pair?{query}")
}

async fn create_bootstrap_pairing(pool: &sqlx::SqlitePool) -> anyhow::Result<(String, String)> {
    let principal_id = new_entity_id();
    let now_ts = now_unix();
    sqlx::query(
        "INSERT INTO principals (id, display_name, created_at,is_admin) VALUES (?, 'Admin', ?,1)",
    )
    .bind(entity_id_bytes(&principal_id).as_slice())
    .bind(now_ts)
    .execute(pool)
    .await?;

    let bot_id = new_entity_id();
    sqlx::query(
        r#"
        INSERT INTO bots (
            id, owner_principal_id, name, slug, instructions,
            default_model, chat_model, accent_color, created_at
        )
        VALUES (?, ?, 'Boots', 'default', ?, NULL, NULL, '#3b82f6', ?)
        "#,
    )
    .bind(entity_id_bytes(&bot_id).as_slice())
    .bind(entity_id_bytes(&principal_id).as_slice())
    .bind("You are Boots, a helpful Grok-like assistant.")
    .bind(now_ts)
    .execute(pool)
    .await?;

    Ok(crate::routes::pairing::issue(pool, Some(principal_id.as_bytes())).await?)
}
