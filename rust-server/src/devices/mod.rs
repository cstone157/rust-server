//! Audio device management routes stubs.

use actix_web::HttpResponse;

/// List available audio output devices.
pub async fn list_devices() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "devices": [] }))
}

/// Select an active audio output device.
pub async fn select_device() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "message": "Device selection stub" }))
}
