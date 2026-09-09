mod config;
mod error;
pub mod auth;

use error::AppError;
use config::Config;
use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    // Determine config path: CLI arg > env var > default
    let config_path = std::env::args()
        .find(|arg| arg.starts_with("--config="))
        .and_then(|arg| arg.strip_prefix("--config=").map(PathBuf::from))
        .or_else(|| std::env::var("RUST_SERVER_CONFIG").ok().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("config/config.toml"));

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    tracing::info!(config = %config_path.display(), "Loading configuration");

    let config = if config_path.exists() {
        Config::load(&config_path)?
    } else {
        tracing::warn!("Config file not found, using defaults");
        Config::default_config()
    };

    tracing::info!(
        host = %config.server.host,
        port = config.server.port,
        log_level = %config.logging.level,
        "Configuration loaded successfully"
    );

    // Server is not yet implemented - placeholder for future phases
    tracing::info!("Rust Media Server (configuration system only)");

    Ok(())
}
