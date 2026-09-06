/// Authentication API route stubs.

use actix_web::HttpResponse;

pub async fn register() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "message": "Register endpoint" }))
}

pub async fn verify_totp() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "message": "TOTP verification" }))
}

pub async fn login() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "token": "" }))
}
