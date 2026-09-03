use actix_web::{web, HttpResponse};
use serde::{Deserialize, Serialize};
use tracing::info;

use super::{qr, AuthState, TotpConfig, TotpError};

/// Request body for registration.
#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
}

/// Response after successful registration.
#[derive(Debug, Serialize)]
pub struct RegisterResponse {
    pub username: String,
    pub secret: String,
    pub provisioning_uri: String,
    /// Base64-encoded inline SVG QR code for scanning with authenticator apps
    pub qr_code_svg: String,
}

/// Request body for TOTP verification.
#[derive(Debug, Deserialize)]
pub struct VerifyTotpRequest {
    pub username: String,
    pub token: String,
}

/// Response after successful verification.
#[derive(Debug, Serialize)]
pub struct VerifyTotpResponse {
    pub verified: bool,
}

/// Stub endpoint for user registration.
pub async fn register(
    state: web::Data<AuthState>,
    body: actix_web::web::Json<RegisterRequest>,
) -> HttpResponse {
    let username = body.into_inner().username;

    // Generate TOTP secret and provisioning URI
    let config = TotpConfig::new("RustMediaServer", &username);

    let secret = match config.generate_secret() {
        Ok(s) => s,
        Err(e) => {
            info!("Failed to generate secret for user '{}': {}", username, e);
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": "failed_to_generate_secret",
                "message": e.to_string(),
            }));
        }
    };

    let provisioning_uri = match config.provisioning_uri(&secret) {
        Ok(uri) => uri,
        Err(e) => {
            info!("Failed to generate provisioning URI for user '{}': {}", username, e);
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": "failed_to_generate_provisioning_uri",
                "message": e.to_string(),
            }));
        }
    };

    // Store the secret temporarily (in Phase 3 this will be persisted to SQLite)
    {
        let mut secrets = state.totp_secrets.lock().unwrap();
        secrets.push((username.clone(), secret.clone()));
    }

    info!("Registered user '{}', pending TOTP verification", username);

    // Generate QR code SVG for the frontend to display
    let qr_code_svg = match qr::generate_totp_svg(
        "RustMediaServer",
        &username,
        &secret,
        256, // 256x256 pixel size
    ) {
        Ok(svg) => svg,
        Err(e) => {
            info!("Failed to generate QR code for user '{}': {}", username, e);
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": "failed_to_generate_qr_code",
                "message": e.to_string(),
            }));
        }
    };

    HttpResponse::Ok().json(RegisterResponse {
        username,
        secret,
        provisioning_uri,
        qr_code_svg,
    })
}

/// Stub endpoint for TOTP verification.
pub async fn verify_totp(
    state: web::Data<AuthState>,
    body: actix_web::web::Json<VerifyTotpRequest>,
) -> HttpResponse {
    let username = body.username.clone();
    let token = body.token.clone();

    // Look up the user's secret (clone to avoid holding the mutex lock)
    let secret = {
        let secrets = state.totp_secrets.lock().unwrap();
        secrets.iter().find(|(u, _)| u == &username).map(|(_, s)| s.clone())
    };

    let Some(secret) = secret else {
        info!("TOTP verification failed: user '{}' not found", username);
        return HttpResponse::Unauthorized().json(serde_json::json!({
            "error": "user_not_found",
            "message": "User not registered or pending registration",
        }));
    };

    // Verify the token
    let config = TotpConfig::new("RustMediaServer", &username);

    match config.verify_token(&secret, &token) {
        Ok(true) => {
            info!("TOTP verified for user '{}'", username);
            HttpResponse::Ok().json(VerifyTotpResponse { verified: true })
        }
        Ok(false) => {
            info!("Invalid TOTP token for user '{}'", username);
            HttpResponse::Unauthorized().json(serde_json::json!({
                "error": "invalid_token",
                "message": "The code you entered is incorrect or expired",
            }))
        }
        Err(TotpError::InvalidToken) => {
            info!("TOTP verification error for user '{}': invalid token format", username);
            HttpResponse::BadRequest().json(serde_json::json!({
                "error": "invalid_token_format",
                "message": "The code you entered has an invalid format",
            }))
        }
        Err(TotpError::Mismatch { expected, got }) => {
            info!("TOTP verification mismatch for user '{}': expected {}, got {}", username, expected, got);
            HttpResponse::InternalServerError().json(serde_json::json!({
                "error": "verification_error",
                "message": "Failed to verify token due to internal error",
            }))
        }
        Err(e) => {
            info!("TOTP verification error for user '{}': {}", username, e);
            HttpResponse::BadRequest().json(serde_json::json!({
                "error": "invalid_request",
                "message": e.to_string(),
            }))
        }
    }
}

/// Stub endpoint for login.
pub async fn login() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "token": "stub-jwt" }))
}
