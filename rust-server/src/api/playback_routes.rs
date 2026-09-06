/// Playback control API routes stubs.

use actix_web::HttpResponse;

pub async fn start() -> HttpResponse { HttpResponse::Ok().json(serde_json::json!({})) }
pub async fn pause_playback() -> HttpResponse { HttpResponse::Ok().json(serde_json::json!({})) }
pub async fn resume() -> HttpResponse { HttpResponse::Ok().json(serde_json::json!({})) }
pub async fn stop() -> HttpResponse { HttpResponse::Ok().json(serde_json::json!({})) }
pub async fn next_track() -> HttpResponse { HttpResponse::Ok().json(serde_json::json!({})) }
pub async fn prev_track() -> HttpResponse { HttpResponse::Ok().json(serde_json::json!({})) }
pub async fn get_volume() -> HttpResponse { HttpResponse::Ok().json(serde_json::json!({ "volume": 50 })) }
pub async fn set_volume() -> HttpResponse { HttpResponse::Ok().json(serde_json::json!({ "volume": 50 })) }
pub async fn get_queue() -> HttpResponse { HttpResponse::Ok().json(serde_json::json!({ "items": [] })) }
