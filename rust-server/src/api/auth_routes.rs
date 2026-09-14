use actix_web::{web, HttpResponse, Responder};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::Utc;
use tracing::info;

use crate::error::AppError;
use crate::media::database::MediaDatabase;
use crate::media::models::User;
use crate::auth::{generate_totp_secret, verify_totp_token, generate_qr_code, verify_password};
use crate::auth::jwt::{create_token_pair_from_refresh, validate_refresh_token, ACCESS_TOKEN_EXPIRY_HOURS};

/// Register auth routes (preferred over register_services).
pub fn init(config: &mut web::ServiceConfig) {
    config.service(
        web::scope("/auth")
            .route("/register", web::post().to(register))
            .route("/qrcode", web::get().to(get_qr_code))
            .route("/verify-totp", web::post().to(verify_totp))
            .route("/login", web::post().to(login))
            .route("/refresh", web::post().to(refresh_token)),
    );
}

/// Deprecated: use init() instead.
pub fn register_services(config: &mut web::ServiceConfig) {
    init(config);
}

// ---------------------------------------------------------------------------
// Request / response types
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub password: String,
    pub email: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RegisterResponse {
    pub id: String,
    pub username: String,
    pub totp_secret: String,
    pub qr_code_svg: String,
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct VerifyTotpRequest {
    pub username: String,
    pub token: String,
}

#[derive(Debug, Serialize)]
pub struct VerifyTotpResponse {
    pub verified: bool,
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub message: String,
}

// ---------------------------------------------------------------------------
// POST /auth/register  —  generate TOTP secret + QR code SVG
// ---------------------------------------------------------------------------

async fn register(body: web::Json<RegisterRequest>, db: web::Data<MediaDatabase>) -> impl Responder {
    let password_hash = body.password.clone();
    let user_id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    // Generate TOTP secret & QR code *before* persisting
    let totp_secret = generate_totp_secret();
    let qr_svg = generate_qr_code_svg(&totp_secret, "MediaServer", &body.username)
        .unwrap_or_else(|_| String::from("<svg>Error generating QR</svg>"));

    // Build a User struct and insert into database (TOTP not yet verified)
    let user = User {
        id: Uuid::parse_str(&user_id).unwrap_or(Uuid::new_v4()),
        username: body.username.clone(),
        email: body.email.clone(),
        password_hash,
        totp_secret: Some(totp_secret.clone()),
        totp_verified: false,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };

    match db.insert_user(&user) {
        Ok(_) => info!(user_id = %user_id, username = %body.username, "User registered (pending TOTP verification)"),
        Err(e) => return HttpResponse::Conflict().json(serde_json::json!({
            "error": format!("Username already taken or DB error: {}", e)
        })),
    }

    HttpResponse::Created().json(RegisterResponse {
        id: user_id,
        username: body.username.clone(),
        totp_secret,
        qr_code_svg: qr_svg,
        message: format!(
            "Registration successful. Scan the QR code with your authenticator app and verify with /auth/verify-totp."
        ),
    })
}

// ---------------------------------------------------------------------------
// GET /auth/qrcode?secret=...&username=...  —  return QR code SVG
// ---------------------------------------------------------------------------

async fn get_qr_code(query: web::Query<std::collections::HashMap<String, String>>) -> impl Responder {
    let secret = match query.get("secret") {
        Some(s) if !s.is_empty() => s.clone(),
        _ => return HttpResponse::BadRequest().json(serde_json::json!({
            "error": "Missing 'secret' query parameter"
        })),
    };

    let username = query.get("username").cloned().unwrap_or_else(|| "user".to_string());

    let qr_svg = generate_qr_code_svg(&secret, "MediaServer", &username)
        .unwrap_or_else(|_| String::from("<svg>Error generating QR</svg>"));

    HttpResponse::Ok()
        .content_type("image/svg+xml")
        .body(qr_svg)
}

// ---------------------------------------------------------------------------
// POST /auth/verify-totp  —  verify TOTP token & mark as verified
// ---------------------------------------------------------------------------

async fn verify_totp(body: web::Json<VerifyTotpRequest>, db: web::Data<MediaDatabase>) -> impl Responder {
    // Look up user by username
    let user = match db.find_user_by_username(&body.username) {
        Ok(Some(u)) => u,
        Ok(None) => return HttpResponse::Unauthorized().json(serde_json::json!({
            "error": "User not found"
        })),
        Err(e) => return HttpResponse::InternalServerError().json(serde_json::json!({
            "error": format!("Database error: {}", e)
        })),
    };

    // Check if TOTP is already verified
    if user.totp_verified {
        return HttpResponse::BadRequest().json(serde_json::json!({
            "error": "TOTP already verified for this user",
            "verified": true,
        }));
    }

    // Verify the token against the stored secret
    let secret = match user.totp_secret {
        Some(ref s) if !s.is_empty() => s.clone(),
        _ => return HttpResponse::BadRequest().json(serde_json::json!({
            "error": "No TOTP secret configured for this user",
            "verified": false,
        })),
    };

    match verify_totp_token(&secret, &body.token) {
        Ok(true) => {
            // Mark as verified in the database
            if let Err(e) = db.verify_totp(&user.id.to_string()) {
                return HttpResponse::InternalServerError().json(serde_json::json!({
                    "error": format!("Failed to update verification status: {}", e),
                    "verified": false,
                }));
            }

            info!(username = %body.username, "TOTP verified successfully");

            // Issue JWT tokens immediately after successful verification
            let (access_token, refresh_token) = match auth::create_token_pair_from_refresh(&user.id.to_string(), &user.username) {
                Ok(tokens) => tokens,
                Err(e) => {
                    tracing::error!(username = %body.username, error = %e, "Failed to create token pair after TOTP verification");
                    return HttpResponse::InternalServerError().json(serde_json::json!({
                        "error": format!("Token generation failed: {}", e),
                        "verified": false,
                    }));
                }
            };

            HttpResponse::Ok().json(VerifyTotpResponse {
                verified: true,
                access_token: Some(access_token),
                refresh_token: Some(refresh_token),
                message: "TOTP verified. You are now authenticated.".to_string(),
            })
        }
        Ok(false) => HttpResponse::Unauthorized().json(serde_json::json!({
            "error": "Invalid TOTP code",
            "verified": false,
        })),
        Err(e) => HttpResponse::InternalServerError().json(serde_json::json!({
            "error": format!("TOTP verification error: {}", e),
            "verified": false,
        })),
    }
}

/// Request body for the login endpoint
#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

/// Response body after successful login
#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: u64,
    pub totp_verified: bool,
}

/// Request body for the refresh endpoint
#[derive(Debug, Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

/// Response body after successful token refresh
#[derive(Debug, Serialize)]
pub struct RefreshResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: u64,
}

/// Login endpoint — authenticate user with username/password (and optionally TOTP)
async fn login(
    db: web::Data<MediaDatabase>,
    body: web::Json<LoginRequest>,
) -> impl Responder {
    let LoginRequest { username, password } = body.into_inner();

    // 1. Look up user by username (synchronous DB call)
    let user = match db.find_user_by_username(&username) {
        Ok(Some(u)) => u,
        Ok(None) => {
            return HttpResponse::Unauthorized().json(serde_json::json!({
                "error": "Invalid username or password"
            }));
        }
        Err(e) => {
            tracing::error!(username = %username, error = %e, "Failed to look up user for login");
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": "Internal server error"
            }));
        }
    };

    // 2. Verify password
    let password_valid = match auth::verify_password(&password, &user.password_hash) {
        Ok(valid) => valid,
        Err(e) => {
            tracing::error!(username = %username, error = %e, "Password verification failed");
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": "Internal server error"
            }));
        }
    };

    if !password_valid {
        return HttpResponse::Unauthorized().json(serde_json::json!({
            "error": "Invalid username or password"
        }));
    }

    // 3. If TOTP is not yet verified, we still issue tokens but flag it in the response
    //    (The frontend can then prompt for TOTP and call /auth/totp/verify)
    let totp_verified = user.totp_verified;

    // 4. Create token pair
    let (access_token, refresh_token) = match auth::create_token_pair_from_refresh(&user.id.to_string(), &user.username) {
        Ok(tokens) => tokens,
        Err(e) => {
            tracing::error!(user_id = %user.id, error = %e, "Failed to create tokens on login");
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": "Internal server error"
            }));
        }
    };

    HttpResponse::Ok().json(LoginResponse {
        access_token,
        refresh_token,
        token_type: "Bearer".to_string(),
        expires_in: auth::jwt::ACCESS_TOKEN_EXPIRY_HOURS * 3600,
        totp_verified,
    })
}

/// Refresh endpoint — validate refresh token and issue new token pair
async fn refresh_token(
    req: web::Json<RefreshRequest>,
) -> impl Responder {
    let RefreshRequest { refresh_token } = req.into_inner();

    // 1. Validate the refresh token (ensures it's a refresh token, not expired, etc.)
    let claims = match auth::validate_refresh_token(&refresh_token) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!(error = %e, "Invalid refresh token");
            return HttpResponse::Unauthorized().json(serde_json::json!({
                "error": "Invalid or expired refresh token"
            }));
        }
    };

    // 2. Create new token pair
    let (access_token, new_refresh_token) = match auth::create_token_pair_from_refresh(&claims.sub, &claims.username) {
        Ok(tokens) => tokens,
        Err(e) => {
            tracing::error!(user_id = %claims.sub, error = %e, "Failed to create token pair on refresh");
            return HttpResponse::InternalServerError().json(serde_json::json!({
                "error": "Internal server error"
            }));
        }
    };

    HttpResponse::Ok().json(RefreshResponse {
        access_token,
        refresh_token: new_refresh_token,
        token_type: "Bearer".to_string(),
        expires_in: auth::jwt::ACCESS_TOKEN_EXPIRY_HOURS * 3600,
    })
}
