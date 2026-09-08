use actix_web::{web, HttpResponse};

pub fn register_services(config: &mut web::ServiceConfig) {
    config.service(
        web::scope("/media")
            .route("", web::get().to(list_media))
            .route("/search", web::get().to(search_media))
            .route("/{id}", web::get().to(get_media_info)),
    );
}

async fn list_media() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}

async fn search_media() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}

async fn get_media_info(_path: web::Path<String>) -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}
