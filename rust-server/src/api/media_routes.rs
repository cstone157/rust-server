/// Media library API routes stubs.

use actix_web::{HttpResponse, web};

pub async fn get_library() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "items": [] }))
}

pub async fn search_media() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "results": [] }))
}

pub async fn get_media_info(id: web::Path<String>) -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "id": *id }))
}
