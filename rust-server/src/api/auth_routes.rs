use actix_web::{web, HttpResponse, Responder};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::Utc;
use tracing::info;

use crate::error::AppError;
use crate::media::database::MediaDatabase;
use crate::media::models::User;
use crate::auth::{generate_totp_secret, verify_totp_token, generate_qr_code_svg};

pub fn register_services(config: &mut web::ServiceConfig) {
    config.service(
        web::scope("/auth")
            .app_data(web::Data::<MediaDatabase>::new(
                MediaDatabase::new("data/media-server.db").expect("Failed to open database"),
            ))
            .route("/register", web::post().to(register))
            .route("/qrcode", web::get().to(get_qr_code))
            .route("/verify-totp", web::post().to(verify_totp))
            .route("/login", web::post().to(login))
            .route("/refresh", web::post().to(refresh_token)),
    );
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
            use crate::auth::{Claims, create_access_token, create_refresh_token};
            let access = create_access_token(&user.id.to_string(), &user.username);
            let refresh = create_refresh_token(&user.id.to_string(), &user.username);

            HttpResponse::Ok().json(VerifyTotpResponse {
                verified: true,
                access_token: Some(access),
                refresh_token: Some(refresh),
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

// ---------------------------------------------------------------------------
// Stubs for remaining endpoints (to be implemented later)
// ---------------------------------------------------------------------------

async fn login() -> impl Responder {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}

async fn refresh_token() -> impl Responder {
    HttpResponse::InternalServerError().json(serde_json::json!({
        "error": "Not yet implemented"
    }))
}
