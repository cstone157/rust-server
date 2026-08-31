//! API route definitions.
//!
//! Combines all sub-routes into a single service configuration.

mod auth_routes;
mod media_routes;
mod playback_routes;
mod device_routes;

/// Configure all API routes on the Actix-web server.
pub fn config(cfg: &mut actix_web::web::ServiceConfig) {
    // Auth routes
    cfg.service(
        actix_web::web::scope("/auth")
            .route("/verify-totp", actix_web::web::post().to(auth_routes::verify_totp))
            .route("/login", actix_web::web::post().to(auth_routes::login)),
    );

    // Media routes
    cfg.service(
        actix_web::web::scope("/media")
            .route("/library", actix_web::web::get().to(media_routes::get_library))
            .route("/search", actix_web::web::get().to(media_routes::search_media))
            .route("/{id}", actix_web::web::get().to(media_routes::get_media_info)),
    );

    // Playback routes
    cfg.service(
        actix_web::web::scope("/playback")
            .route("/play", actix_web::web::post().to(playback_routes::play))
            .route("/pause", actix_web::web::post().to(playback_routes::pause_playback))
            .route("/resume", actix_web::web::post().to(playback_routes::resume))
            .route("/stop", actix_web::web::post().to(playback_routes::stop))
            .route("/next", actix_web::web::post().to(playback_routes::next_track))
            .route("/prev", actix_web::web::post().to(playback_routes::prev_track))
            .route("/volume", actix_web::web::get().to(playback_routes::get_volume))
            .route("/volume", actix_web::web::put().to(playback_routes::set_volume))
            .route("/queue", actix_web::web::get().to(playback_routes::get_queue)),
    );

    // Device routes
    cfg.service(
        actix_web::web::scope("/devices")
            .route("", actix_web::web::get().to(device_routes::list_devices))
            .route("/select", actix_web::web::post().to(device_routes::select_device)),
    );
}
