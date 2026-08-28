mod error;
mod config;

// Module organization (scaffolded for future implementation)
mod auth;
mod media;
mod playback;
mod api;
mod ws;

use tracing_subscriber::{
    EnvFilter,
    layer::SubscriberExt,
    util::SubscriberInitExt,
};

fn main() -> anyhow::Result<()> {
    // Initialize logging based on config level
    let config = config::Config::load()?;

    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| env_filter_from_string(&config.logging.level));

    tracing_subscriber::registry()
        .with(filter)
        .init();

    // Print configuration summary
    println!("{}\n", config.fmt_summary());

    tracing::info!("Configuration loaded successfully");

    Ok(())
}

fn env_filter_from_string(level: &str) -> EnvFilter {
    match level.to_lowercase().as_str() {
        "trace" => EnvFilter::new("trace"),
        "debug" => EnvFilter::new("debug"),
        "info" => EnvFilter::new("info"),
        "warn" => EnvFilter::new("warn"),
        "error" => EnvFilter::new("error"),
        _ => EnvFilter::new("info"),
    }
}

