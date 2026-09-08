use actix_web::{web, HttpResponse};

pub fn register_services(config: &mut web::ServiceConfig) {
    config.service(
        web::scope("/devices")
            .route("", web::get().to(list_devices))
            .route("/select", web::post().to(select_device)),
    );
}

async fn list_devices() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}

async fn select_device() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}
