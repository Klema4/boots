mod auth;
mod config;
mod connectors;
mod db;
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

use anyhow::Context;
use axum::{Router, routing::get};
use clap::{Parser, Subcommand};
use std::net::SocketAddr;
use std::path::PathBuf;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::config::Config;
use crate::model_settings::{load_global, save_global, GlobalModelSettings};
use crate::models::ModelRegistry;
use crate::state::AppState;

#[derive(Parser)]
#[command(name = "boots-server", about = "Boots self-hosted API server")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Run the HTTP API (default)
    Serve,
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
        Commands::Serve => serve().await,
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
    let listen = config.listen.clone();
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

    let state = AppState::new(pool, config, models, global_models);

    let app = Router::new()
        .merge(routes::api_v1())
        .route("/health", get(routes::health))
        .with_state(state.clone())
        .layer(TraceLayer::new_for_http());

    let addr: SocketAddr = listen.parse().context("invalid listen address")?;
    tracing::info!(%addr, "boots-server listening");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    routines::start(state);
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    tokio::signal::ctrl_c()
        .await
        .expect("failed to install CTRL+C handler");
    tracing::info!("shutting down");
}