use actix_web::{web, HttpResponse};
use headers::HeaderMap;
use serde::{Deserialize, Serialize};
use tracing::info;

use super::{qr, AuthState, JwtConfig, TotpConfig, TotpError};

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

/// Response after successful TOTP verification (enables login).
#[derive(Debug, Serialize)]
pub struct VerifyTotpResponse {
    pub verified: bool,
}

/// Request body for logout.
#[derive(Debug, Deserialize)]
pub struct LogoutRequest {
    /// Optional explicit access token to invalidate (not required)
    #[serde(default)]
    pub access_token: Option<String>,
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

/// Login request body.
#[derive(Debug, serde::Deserialize)]
pub struct LoginRequest {
    pub username: String,
    #[serde(default = "default_totp")]
    pub totp_token: String,
}

fn default_totp() -> String {
    String::new()
}

/// Login response with JWT token pair.
#[derive(Debug, serde::Serialize)]
pub struct LoginResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: u64,
}

/// Refresh token request body.
#[derive(Debug, serde::Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

/// Login endpoint - verifies TOTP token and returns JWT access+refresh token pair.
/// 
/// In Phase 3, this will query the database for user credentials.
/// For now, uses in-memory TOTP secrets from the register flow.
pub async fn login(
    state: web::Data<AuthState>,
    body: web::Json<LoginRequest>,
) -> Result<HttpResponse, actix_web::Error> {
    let username = body.username.as_str();
    let totp_token = body.totp_token.as_str();

    // Look up the user's TOTP secret from in-memory storage (Phase 3: DB lookup)
    let secret = {
        let secrets = state.totp_secrets.lock().unwrap();
        secrets.iter().find(|(u, _)| u == username).map(|(_, s)| s.clone())
    };

    let Some(secret) = secret else {
        info!("Login failed: user '{}' not registered", username);
        return Ok(HttpResponse::Unauthorized().json(serde_json::json!({
            "error": "user_not_found",
            "message": "User not registered. Complete registration first.",
        })));
    };

    // Verify TOTP token if provided (Phase 3: password check replaces this)
    if !totp_token.is_empty() {
        let config = TotpConfig::new("RustMediaServer", username);
        match config.verify_token(&secret, totp_token) {
            Ok(true) => {},
            Ok(false) | Err(_) => {
                info!("Login failed: invalid TOTP for user '{}'", username);
                return Ok(HttpResponse::Unauthorized().json(serde_json::json!({
                    "error": "invalid_totp",
                    "message": "TOTP verification failed. Check your authenticator app.",
                })));
            }
        }
    }

    // Generate JWT token pair
    let jwt_config = &state.jwt_config;
    let tokens = jwt_config.create_token_pair(username)?;

    info!("User '{}' logged in successfully", username);
    Ok(HttpResponse::Ok().json(tokens))
}

/// Refresh endpoint - validates refresh token and returns new access+refresh pair.
/// 
/// The refresh token is validated and a fresh token pair is issued.
/// In Phase 3, this will also check token revocation/blacklist in the database.
pub async fn refresh(
    state: web::Data<AuthState>,
    headers: HeaderMap,
) -> HttpResponse {
    // Extract Bearer token from Authorization header
    let auth_header = match headers.get("authorization").and_then(|v| v.to_str().ok()) {
        Some(v) => v,
        None => {
            return HttpResponse::Unauthorized().json(serde_json::json!({
                "error": "missing_authorization",
                "message": "Authorization header with Bearer token is required",
            }));
        }
    };

    let refresh_token = match JwtConfig::extract_bearer_token(auth_header) {
        Ok(t) => t,
        Err(_) => {
            return HttpResponse::Unauthorized().json(serde_json::json!({
                "error": "invalid_authorization_format",
                "message": "Authorization header must be in format: Bearer <token>",
            }));
        }
    };

    // Validate the refresh token and extract claims
    let jwt_config = &state.jwt_config;
    let claims = match jwt_config.validate_refresh_token(refresh_token) {
        Ok(c) => c,
        Err(e) => {
            info!("Token refresh failed: {}", e);
            return HttpResponse::Unauthorized().json(serde_json::json!({
                "error": "invalid_token",
                "message": "Refresh token is invalid, expired, or has been revoked",
            }));
        }
    };

    let username = claims.claims.sub.as_str();

    // Issue new token pair (Phase 3: could revoke old refresh token here)
    let tokens = match jwt_config.create_token_pair(username) {
        Ok(t) => t,
        Err(e) => {
            info!("Token creation failed: {}", e);
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": "token_creation_failed",
                "message": "Failed to create new tokens",
            }));
        }
    };

    info!("Token refreshed for user '{}'", username);
    HttpResponse::Ok().json(tokens)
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
    }
}

/// Stub login - replaced by full implementation in login().
pub async fn login_stub() -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({ "token": "stub-jwt" }))
}
