mod api;
mod auth;
mod config;
mod error;
mod media;

use actix_cors::Cors;
use actix_web::{web, App, HttpServer};
use config::Config;
use media::MediaDatabase;
use std::path::PathBuf;

const DEFAULT_DB_PATH: &str = "data/media.db";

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

    // Initialize database
    let db_path = DEFAULT_DB_PATH;
    let db = web::Data::new(MediaDatabase::new(db_path)?);

    let server_host = config.server.host.clone();
    let server_port = config.server.port;

    tracing::info!(db_path = db_path, "Starting HTTP server");

    let server = HttpServer::new(move || {
        App::new()
            .app_data(db.clone())
            .wrap(
                Cors::default()
                    .allow_any_origin()
                    .allow_any_method()
                    .allow_any_header()
                    .max_age(3600),
            )
            // Public routes (no auth required)
            .service(
                web::scope("/api")
                    // Auth routes
                    .configure(|cfg| api::auth_routes::init(cfg))
                    // Media routes
                    .configure(|cfg| api::media_routes::init(cfg)),
            )
    });

    let server = server.bind(format!("{}:{}", server_host, server_port))?;

    tracing::info!(address = %server.addrs()[0], "Server started");

    server.run()?;

    Ok(())
}
