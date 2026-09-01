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
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use actix_web::{web, App, HttpServer, HttpResponse};
use actix_cors::Cors;

/// ─── Shared Application State ─────────────────────────────
///
/// Cloneable references to all major subsystems, passed to every handler.
pub struct AppState {
    pub db: web::Data<database::Database>,
    pub media_state: web::Data<media::MediaState>,
    pub playback_state: web::Data<playback::PlaybackState>,
    pub auth_state: web::Data<auth::AuthState>,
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

    Ok(AppState {
        db,
        media_state: web::Data::new(media::MediaState::new(config.media.scan_directories.clone())),
        playback_state: web::Data::new(playback::PlaybackState::new()),
        auth_state: web::Data::new(auth::AuthState::new()),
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

    // Auth endpoints (public)
    cfg.service(
        web::scope("/api/auth")
            .service(
                web::resource("/register").route(web::post().to(auth::routes::register))
            )
            .service(
                web::resource("/verify-totp").route(web::post().to(auth::routes::verify_totp))
            )
            .service(
                web::resource("/login").route(web::post().to(auth::routes::login)),
            ),
    );

    // Media endpoints
    cfg.service(
        web::scope("/api")
            .service(
                web::resource("/media/library").route(web::get().to(media::routes::list_media))
            )
            .service(
                web::resource("/media/search")
                    .route(web::get().to(media::routes::search_media)),
            )
            .service(
                web::resource("/media/{id}")
                    .route(web::get().to(media::routes::get_media_info)),
            ),
    );

    // Playback endpoints
    cfg.service(
        web::scope("/api/playback")
            .service(
                web::resource("/play").route(web::post().to(playback::routes::start))
            )
            .service(
                web::resource("/pause").route(web::post().to(playback::routes::pause))
            )
            .service(
                web::resource("/resume").route(web::post().to(playback::routes::resume))
            )
            .service(
                web::resource("/stop").route(web::post().to(playback::routes::stop))
            )
            .service(
                web::resource("/next").route(web::post().to(playback::routes::skip_next))
            )
            .service(
                web::resource("/prev").route(web::post().to(playback::routes::skip_prev))
            )
            .service(
                web::resource("/volume")
                    .route(web::get().to(playback::routes::get_volume))
                    .route(web::put().to(playback::routes::set_volume))
            )
            .service(
                web::resource("/queue").route(web::get().to(playback::routes::get_queue)),
            ),
    );

    // Device endpoints
    cfg.service(
        web::scope("/api/devices")
            .service(
                web::resource("").route(web::get().to(devices::list_devices))
            )
            .service(
                web::resource("/select").route(web::post().to(devices::select_device)),
            ),
    );

    // WebSocket endpoint
    cfg.service(
        web::resource("/ws/control")
            .route(web::get().to(ws::websocket_endpoint)),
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

    HttpServer::new(move || {
        let state = create_state(&config).unwrap_or_else(|e| {
            eprintln!("Failed to create app state: {}", e);
            std::process::exit(1);
        });

        App::new()
            .wrap(configure_cors())
            .app_data(web::Data::new(state))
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

