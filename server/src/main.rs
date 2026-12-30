mod bot_messages;
mod auth;
mod config;
mod connectors;
mod db;
mod desktop;
mod discord;
mod ids;
mod memory;
mod model_settings;
mod models;
mod openrouter;
mod routes;
mod questions;
mod routines;
mod secrets;
mod setup;
mod state;
mod vault;

use anyhow::Context;
use axum::{Router, routing::get};
use clap::{Parser, Subcommand};
use std::net::SocketAddr;
use std::path::PathBuf;
use tower_http::{
    CompressionLevel,
    compression::{
        CompressionLayer,
        predicate::{DefaultPredicate, NotForContentType, Predicate},
    },
    trace::TraceLayer,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::config::Config;
use crate::model_settings::{load_global, save_global};
use crate::models::ModelRegistry;
use crate::state::AppState;

pub use boots_updates::VERSION;

#[derive(Parser)]
#[command(name = "boots-server", version = VERSION, about = "Boots self-hosted API server")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Run the HTTP API (default)
    Serve,
    /// List account IDs, or issue a one-time sign-in code for an account.
    Accounts {
        #[arg(long)]
        device_code: Option<String>,
    },
    /// Show a one-time code, also as a QR code, that signs a device in to the admin account.
    Pair,
    /// Interactive first-run setup (TUI)
    Setup {
        /// Path to secrets.env
        #[arg(long, env = "BOOTS_ENV_FILE")]
        env_file: Option<PathBuf>,
        #[arg(long, env = "BOOTS_DATA_DIR")]
        data_dir: Option<PathBuf>,
        #[arg(long)]
        non_interactive: bool,
        #[arg(long, env = "BOOTS_PUBLIC_URL")]
        public_url: Option<String>,
        #[arg(long, env = "OPENROUTER_API_KEY")]
        openrouter_key: Option<String>,
        #[arg(long, env = "BOOTS_ADMIN_EMAIL")]
        admin_email: Option<String>,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command.unwrap_or(Commands::Serve) {
        Commands::Setup {
            env_file,
            data_dir,
            non_interactive,
            public_url,
            openrouter_key,
            admin_email,
        } => {
            let mut opts = setup::SetupOptions::default();
            if let Some(p) = env_file {
                opts.env_file = p;
            }
            if let Some(d) = data_dir {
                opts.data_dir = d;
            }
            opts.non_interactive = non_interactive;
            opts.public_url = public_url;
            opts.openrouter_key = openrouter_key;
            opts.admin_email = admin_email;
            setup::run_setup(opts).await
        }
        Commands::Accounts { device_code } => {
            setup::ensure_config_loaded();
            let pool = db::init_pool(&Config::from_env()?).await?;
            db::run_migrations(&pool).await?;
            let users = sqlx::query_as::<_, (Vec<u8>, String, bool)>(
                "SELECT id, coalesce(display_name,'Member'), is_admin FROM principals
                 WHERE id<>X'A0000000000070008000000000000001' ORDER BY created_at",
            )
            .fetch_all(&pool)
            .await?;
            for (id, name, admin) in users {
                let uid = ids::entity_id_to_string(&id)?;
                if let Some(target) = &device_code {
                    if target == &uid {
                        let (code, expires) = routes::pairing::issue(&pool, Some(&id)).await?;
                        println!("One-time device code for {uid} (expires {expires}): {code}");
                        return Ok(());
                    }
                } else {
                    println!("{uid}  {}  {name}", if admin { "admin" } else { "member" });
                }
            }
            anyhow::ensure!(device_code.is_none(), "Unknown account");
            Ok(())
        }
        Commands::Pair => {
            setup::ensure_config_loaded();
            let config = Config::from_env()?;
            let pool = db::init_pool(&config).await?;
            db::run_migrations(&pool).await?;
            setup::print_pairing(&pool, config.public_url.as_deref()).await
        }
        Commands::Serve => serve().await,
    }
}

async fn watch_updates(state: AppState) {
    loop {
        match boots_updates::check().await {
            Ok(latest) => {
                let mut known = state.server_update.write().await;
                if *known != latest {
                    if let Some(version) = &latest {
                        tracing::warn!(
                            "Boots Server {version} is available (running {VERSION}). Install it using https://github.com/Klema4/boots/blob/v{version}/docs/server.md#updates"
                        );
                    }
                    *known = latest;
                    drop(known);
                    state.notify_all(boots_stream::LiveEvent::Members);
                }
            }
            Err(error) => tracing::debug!(%error, "Update check failed"),
        }
        tokio::time::sleep(boots_updates::INTERVAL).await;
    }
}

async fn serve() -> anyhow::Result<()> {
    setup::ensure_config_loaded();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "boots_server=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env()?;
    anyhow::ensure!(
        config.jwt_secret.len() >= 32,
        "Run setup or set BOOTS_JWT_SECRET to a random secret of at least 32 bytes"
    );
    let listen = config.listen.clone();
    let _lock = db::lock_data_dir(&config.data_dir)?;
    let pool = db::init_pool(&config).await?;
    db::run_migrations(&pool).await?;

    let mut models = ModelRegistry::load(None)?;
    models.hydrate_from_db(&pool).await?;

    let mut global_models = load_global(&pool).await?;
    if global_models.chat_model.is_none() {
        global_models.chat_model = Some(models.get(crate::models::ModelRole::Chat));
        global_models.sub_agent_model = Some(models.get(crate::models::ModelRole::Decision));
        save_global(&pool, &global_models).await?;
    }

    let mut state = AppState::new(pool, config, models, global_models);
    if let Some(raw) = std::env::var_os("BOOTS_RUNNERS") {
        state.runners = routes::runners::configure(&raw.to_string_lossy(), &state.config.jwt_secret)?.into();
    }

    let app = Router::new()
        .merge(routes::api_v1())
        .route("/health", get(routes::health))
        .with_state(state.clone())
        .layer(
            CompressionLayer::new()
                .quality(CompressionLevel::Fastest)
                // Compressing would hold back a reply that is still being written.
                .compress_when(
                    DefaultPredicate::new().and(NotForContentType::const_new("application/x-ndjson")),
                ),
        )
        .layer(TraceLayer::new_for_http());

    let addr: SocketAddr = listen.parse().context("invalid listen address")?;
    tracing::info!(%addr, "boots-server listening");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    routines::start(state.clone());
    tokio::spawn(watch_updates(state.clone()));
    discord::start(state);
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let interrupt = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install CTRL+C handler")
    };
    // Docker and systemd stop services with SIGTERM.
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
    tracing::info!("shutting down");
}