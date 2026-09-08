//! Rust Media Server — Actix-web application entry point.
//!
//! Wires together configuration, database, modules, middleware, and routes
//! into a production-ready HTTP server skeleton.

mod error;
mod config;
mod auth;
mod media;
mod playback;
mod devices;
mod ws;
mod database;
mod api;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use actix_web::{web, App, HttpServer, HttpResponse};
use actix_web::middleware::from_fn;
use actix_cors::Cors;

/// ─── Shared Application State ─────────────────────────────
///
/// Cloneable references to all major subsystems, passed to every handler.
pub struct AppState {
    pub db: web::Data<database::Database>,
    pub media_state: web::Data<media::MediaState>,
    pub playback_state: web::Data<playback::PlaybackState>,
    pub auth_state: web::Data<auth::AuthState>,
    pub jwt_config: auth::JwtConfig,
    pub server_config: config::ServerConfig,
}

/// Create shared state from configuration.
fn create_state(config: &config::Config) -> anyhow::Result<AppState> {
    let db_path = if let Some(home) = std::env::var_os("HOME") {
        std::path::PathBuf::from(home).join(".local/share/rust-server/data.db")
    } else {
        std::path::PathBuf::from("./data.db")
    };

    let db = web::Data::new(database::Database::new(&db_path)?);
    tracing::info!("Database initialized at {:?}", db_path);

    let jwt_config = auth::JwtConfig::new("default-secret-change-me", 24, 168);

    Ok(AppState {
        db,
        media_state: web::Data::new(media::MediaState::new(config.media.scan_directories.clone())),
        playback_state: web::Data::new(playback::PlaybackState::new()),
        auth_state: web::Data::new(auth::AuthState::new("default-secret-change-me", 24, 168)),
        jwt_config: jwt_config.clone(),
        server_config: config.server.clone(),
    })
}

/// ─── CORS Middleware ──────────────────────────────────────
fn configure_cors() -> Cors {
    Cors::default()
        .allowed_origin("*")   // TODO: restrict in production
        .allowed_methods(vec!["GET", "POST", "PUT", "DELETE", "OPTIONS"])
        .allowed_headers(vec![
            actix_web::http::header::AUTHORIZATION,
            actix_web::http::header::ACCEPT,
            actix_web::http::header::CONTENT_TYPE,
        ])
        .max_age(3600)
}

/// ─── Health Check (public endpoint) ──────────────────────
async fn health_check(state: web::Data<AppState>) -> HttpResponse {
    let db_ok = state.db.conn().execute_batch("SELECT 1;").is_ok();

    HttpResponse::Ok().json(serde_json::json!({
        "status": if db_ok { "ok" } else { "degraded" },
        "database": if db_ok { "connected" } else { "disconnected" },
        "media_directories": state.media_state.scan_directories.len(),
    }))
}

/// ─── Route Configuration ─────────────────────────────────
fn configure_app(cfg: &mut web::ServiceConfig) {
    // Health check (public)
    cfg.service(
        web::resource("/health").route(web::get().to(health_check)),
    );

    // All HTTP API routes (public auth endpoints + protected media/playback/devices)
    cfg.configure(api::config);

    // WebSocket endpoint (protected via auth_scope - HTTP routes only)
    // Note: Real WebSocket authentication will be implemented in Phase 4
    // using query parameter token validation directly in the handler
    cfg.service(
        web::scope("/ws")
            .service(
                web::resource("/control").to(ws::websocket_endpoint),
            ),
    );
}

/// ─── Main Entry Point ────────────────────────────────────
#[actix_web::main]
async fn main() -> std::io::Result<()> {
    // Load configuration
    let config = config::Config::load().map_err(|e| {
        eprintln!("Failed to load config: {}", e);
        std::io::Error::new(std::io::ErrorKind::Other, e.to_string())
    })?;

    tracing::info!("Configuration loaded: {}", config.fmt_summary());

    // Initialize logging
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| env_filter_from_string(&config.logging.level));

    tracing_subscriber::registry()
        .with(filter)
        .init();

    println!("\n{}\n", config.fmt_summary());

    // Build shared state
    let listen_addr = format!("{}:{}", config.server.host, config.server.port);

    // Create a separate JwtConfig for WebSocket authentication app_data
    let ws_jwt_config = auth::JwtConfig::new("default-secret-change-me", 24, 168);

    HttpServer::new(move || {
        let state = create_state(&config).unwrap_or_else(|e| {
            eprintln!("Failed to create app state: {}", e);
            std::process::exit(1);
        });

        App::new()
            .wrap(configure_cors())
            .wrap(from_fn(auth::auth_middleware))
            .app_data(web::Data::new(state))
            .app_data(web::Data::new(ws_jwt_config.clone()))
            .configure(configure_app)
    })
    .bind(&listen_addr)?
    .run()
    .await?;

    Ok(())
}

fn env_filter_from_string(level: &str) -> tracing_subscriber::EnvFilter {
    match level.to_lowercase().as_str() {
        "trace" => tracing_subscriber::EnvFilter::new("trace"),
        "debug" => tracing_subscriber::EnvFilter::new("debug"),
        "info" => tracing_subscriber::EnvFilter::new("info"),
        "warn" => tracing_subscriber::EnvFilter::new("warn"),
        "error" => tracing_subscriber::EnvFilter::new("error"),
        _ => tracing_subscriber::EnvFilter::new("info"),
    }
}

