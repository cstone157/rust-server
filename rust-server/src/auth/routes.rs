use actix_web::HttpResponse;

/// Stub endpoint for user registration.
pub async fn register() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "message": "Registration stub" }))
}

/// Stub endpoint for TOTP verification.
pub async fn verify_totp() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "message": "TOTP verification stub" }))
}

/// Stub endpoint for login.
pub async fn login() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "token": "stub-jwt" }))
}
