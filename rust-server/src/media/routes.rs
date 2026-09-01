use actix_web::{HttpResponse, web};

/// Media library route stubs.

pub async fn list_media() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "items": [] }))
}

pub async fn search_media() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "results": [] }))
}

pub async fn get_media_info(_id: web::Path<String>) -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({}))
}
