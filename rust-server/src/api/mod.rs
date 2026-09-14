pub mod auth_routes;
pub mod media_routes;

use actix_web::web;

/// Configure all API routes. Called once from main.rs with shared app state.
pub fn init(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::scope("/media")
            .route("", web::get().to(media_routes::list_media))
            .route("/search", web::get().to(media_routes::search_media))
            .route("/{id}", web::get().to(media_routes::get_media_info)),
    )
    .service(
        web::scope("/auth")
            .route("/register", web::post().to(auth_routes::register))
            .route("/qrcode", web::get().to(auth_routes::get_qr_code))
            .route("/verify-totp", web::post().to(auth_routes::verify_totp))
            .route("/login", web::post().to(auth_routes::login))
            .route("/refresh", web::post().to(auth_routes::refresh_token)),
    );
}

// Deprecated: use init() instead
pub fn register_services(cfg: &mut web::ServiceConfig) {
    init(cfg);
}
