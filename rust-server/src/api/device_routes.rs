/// Device management API routes stubs.

use actix_web::HttpResponse;

pub async fn list_devices() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "devices": [] }))
}

pub async fn select_device() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "message": "Device selection" }))
}
