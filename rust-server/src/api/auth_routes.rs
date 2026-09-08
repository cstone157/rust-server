use actix_web::{web, HttpResponse};

pub fn register_services(config: &mut web::ServiceConfig) {
    config.service(
        web::scope("/auth")
            .route("/register", web::post().to(register))
            .route("/verify-totp", web::post().to(verify_totp))
            .route("/login", web::post().to(login))
            .route("/refresh", web::post().to(refresh_token)),
    );
}

async fn register() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}

async fn verify_totp() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}

async fn login() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}

async fn refresh_token() -> HttpResponse {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}
