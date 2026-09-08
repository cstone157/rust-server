use actix_web::{web, HttpResponse};

pub fn register_services(config: &mut web::ServiceConfig) {
    config.service(
        web::scope("/playback")
            .route("/state", web::get().to(get_state))
            .route("/play", web::post().to(play))
            .route("/pause", web::post().to(pause))
            .route("/stop", web::post().to(stop))
            .route("/queue", web::get().to(get_queue))
            .route("/volume", web::get().to(get_volume)),
    );
}

async fn get_state() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}

async fn play() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}

async fn pause() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}

async fn stop() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}

async fn get_queue() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}

async fn get_volume() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}
