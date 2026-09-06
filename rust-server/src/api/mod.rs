//! API route definitions.
//!
//! Organizes routes into **public** (auth registration/login) and **protected**
//! (media, playback, devices) scopes.  Protected routes are guarded by the JWT
//! auth middleware so that only authenticated users can access them.

mod auth_routes;
mod media_routes;
mod playback_routes;
mod device_routes;

use crate::auth::AuthConfig;

/// Configure all HTTP API routes on the Actix-web server.
///
/// Public endpoints (`/api/auth/*`) are placed outside the auth middleware scope
/// while every other endpoint is wrapped with JWT validation via `auth_scope()`.
/// 
/// **Note**: WebSocket routes are configured separately in `main.rs` using
/// [`ws::websocket_endpoint`] since they don't fit the standard HTTP route pattern.
pub fn config(cfg: &mut actix_web::web::ServiceConfig) {
    // ─── Public endpoints (no authentication required) ───────────────────

    cfg.service(
        actix_web::web::scope("/api/auth")
            .service(
                actix_web::web::resource("/register")
                    .route(actix_web::web::post().to(auth_routes::register)),
            )
            .service(
                actix_web::web::resource("/verify-totp")
                    .route(actix_web::web::post().to(auth_routes::verify_totp)),
            )
            .service(
                actix_web::web::resource("/login")
                    .route(actix_web::web::post().to(auth_routes::login)),
            ),
    );

    // ─── Protected endpoints (JWT authentication required) ───────────────

    // Media library
    cfg.auth_scope("/api/media")
        .service(
            actix_web::web::resource("/library")
                .route(actix_web::web::get().to(media_routes::list_media)),
        )
        .service(
            actix_web::web::resource("/search")
                .route(actix_web::web::get().to(media_routes::search_media)),
        )
        .service(
            actix_web::web::resource("/{id}")
                .route(actix_web::web::get().to(media_routes::get_media_info)),
        );

    // Playback control
    cfg.auth_scope("/api/playback")
        .service(
            actix_web::web::resource("/play")
                .route(actix_web::web::post().to(playback_routes::start)),
        )
        .service(
            actix_web::web::resource("/pause")
                .route(actix_web::web::post().to(playback_routes::pause_playback)),
        )
        .service(
            actix_web::web::resource("/resume")
                .route(actix_web::web::post().to(playback_routes::resume)),
        )
        .service(
            actix_web::web::resource("/stop")
                .route(actix_web::web::post().to(playback_routes::stop)),
        )
        .service(
            actix_web::web::resource("/next")
                .route(actix_web::web::post().to(playback_routes::next_track)),
        )
        .service(
            actix_web::web::resource("/prev")
                .route(actix_web::web::post().to(playback_routes::prev_track)),
        )
        .service(
            actix_web::web::resource("/volume")
                .route(actix_web::web::get().to(playback_routes::get_volume))
                .route(actix_web::web::put().to(playback_routes::set_volume)),
        )
        .service(
            actix_web::web::resource("/queue")
                .route(actix_web::web::get().to(playback_routes::get_queue)),
        );

    // Device management
    cfg.auth_scope("/api/devices")
        .service(
            actix_web::web::resource("")
                .route(actix_web::web::get().to(device_routes::list_devices)),
        )
        .service(
            actix_web::web::resource("/select")
                .route(actix_web::web::post().to(device_routes::select_device)),
        );
}
