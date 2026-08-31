use actix_web::HttpResponse;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Standardized API error response structure.
#[derive(Debug, Serialize, Deserialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
    pub details: Option<String>,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

/// Application-wide error types organized by domain.
#[derive(Debug, Error)]
pub enum AppError {
    // ─── Configuration Errors ──────────────────────────────
    #[error("config: {0}")]
    Config(#[from] crate::config::ConfigError),

    // ─── Authentication Errors ─────────────────────────────
    #[error("auth: invalid credentials")]
    InvalidCredentials,
    #[error("auth: {0}")]
    Auth(String),

    // ─── Media Library Errors ──────────────────────────────
    #[error("media: file not found '{0}'")]
    MediaNotFound(String),
    #[error("media: unsupported format '{0}'")]
    UnsupportedFormat(String),
    #[error("media: read error '{0}'")]
    MediaRead(String),
    #[error("media: metadata extraction failed for '{0}'")]
    MetadataError(String),

    // ─── Playback Errors ───────────────────────────────────
    #[error("playback: no track selected")]
    NoTrackSelected,
    #[error("playback: invalid file path '{0}'")]
    InvalidFilePath(String),
    #[error("playback: {0}")]
    Playback(String),

    // ─── Audio Device Errors ──────────────────────────────
    #[error("device: no devices available")]
    NoDevicesAvailable,
    #[error("device: device '{0}' not found")]
    DeviceNotFound(String),
    #[error("device: {0}")]
    Device(String),

    // ─── Database Errors ───────────────────────────────────
    #[error("database: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("database: migration failed")]
    MigrationFailed,

    // ─── Network / Parsing Errors ──────────────────────────
    #[error("parse: invalid address '{0}'")]
    ParseAddr(#[from] std::net::AddrParseError),
    #[error("parse: {0}")]
    Parse(String),

    // ─── Generic / Fallback Errors ─────────────────────────
    #[error("internal server error")]
    Internal,
    #[error("not found: {0}")]
    NotFound(String),
}

/// HTTP status code mapping for error responses.
impl AppError {
    pub fn http_status(&self) -> actix_web::http::StatusCode {
        match self {
            // Client errors (4xx)
            Self::Config(_) => actix_web::http::StatusCode::INTERNAL_SERVER_ERROR,
            Self::InvalidCredentials => actix_web::http::StatusCode::UNAUTHORIZED,
            Self::Auth(_) => actix_web::http::StatusCode::UNAUTHORIZED,
            Self::MediaNotFound(_) => actix_web::http::StatusCode::NOT_FOUND,
            Self::UnsupportedFormat(_) => actix_web::http::StatusCode::BAD_REQUEST,
            Self::NoTrackSelected => actix_web::http::StatusCode::BAD_REQUEST,
            Self::InvalidFilePath(_) => actix_web::http::StatusCode::BAD_REQUEST,
            Self::DeviceNotFound(_) => actix_web::http::StatusCode::NOT_FOUND,
            Self::Device(_) => actix_web::http::StatusCode::BAD_REQUEST,
            Self::ParseAddr(_) => actix_web::http::StatusCode::BAD_REQUEST,
            Self::Parse(_) => actix_web::http::StatusCode::BAD_REQUEST,
            Self::NotFound(_) => actix_web::http::StatusCode::NOT_FOUND,

            // Server errors (5xx)
            Self::MediaRead(_) => actix_web::http::StatusCode::INTERNAL_SERVER_ERROR,
            Self::MetadataError(_) => actix_web::http::StatusCode::INTERNAL_SERVER_ERROR,
            Self::Playback(_) => actix_web::http::StatusCode::INTERNAL_SERVER_ERROR,
            Self::NoDevicesAvailable => actix_web::http::StatusCode::SERVICE_UNAVAILABLE,
            Self::Database(_) => actix_web::http::StatusCode::INTERNAL_SERVER_ERROR,
            Self::MigrationFailed => actix_web::http::StatusCode::INTERNAL_SERVER_ERROR,
            Self::Internal => actix_web::http::StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// Return a machine-readable error code for client consumption.
    pub fn error_code(&self) -> &str {
        match self {
            Self::Config(_) => "CONFIG_ERROR",
            Self::InvalidCredentials => "AUTH_INVALID_CREDENTIALS",
            Self::Auth(_) => "AUTH_ERROR",
            Self::MediaNotFound(_) => "MEDIA_NOT_FOUND",
            Self::UnsupportedFormat(_) => "MEDIA_UNSUPPORTED_FORMAT",
            Self::MediaRead(_) => "MEDIA_READ_ERROR",
            Self::MetadataError(_) => "MEDIA_METADATA_ERROR",
            Self::NoTrackSelected => "PLAYBACK_NO_TRACK",
            Self::InvalidFilePath(_) => "PLAYBACK_INVALID_FILE",
            Self::Playback(_) => "PLAYBACK_ERROR",
            Self::NoDevicesAvailable => "DEVICE_NO_DEVICES",
            Self::DeviceNotFound(_) => "DEVICE_NOT_FOUND",
            Self::Device(_) => "DEVICE_ERROR",
            Self::Database(_) => "DATABASE_ERROR",
            Self::MigrationFailed => "DATABASE_MIGRATION_ERROR",
            Self::ParseAddr(_) => "PARSE_ADDRESS_ERROR",
            Self::Parse(_) => "PARSE_ERROR",
            Self::NotFound(_) => "NOT_FOUND",
            Self::Internal => "INTERNAL_ERROR",
        }
    }

    /// Convert to a structured API error response with details.
    pub fn to_api_error(&self) -> ApiError {
        let details = match self {
            AppError::MediaNotFound(path) => Some(format!("Path: {}", path)),
            AppError::DeviceNotFound(name) => Some(format!("Device name: {}", name)),
            _ => None,
        };

        ApiError {
            code: self.error_code().to_string(),
            message: self.to_string(),
            details,
        }
    }
}

/// Convert AppError into an actix-web HttpResponse.
impl From<AppError> for HttpResponse {
    fn from(err: AppError) -> Self {
        HttpResponse::build(err.http_status()).json(err.to_api_error())
    }
}

/// Implement actix-web's ResponseError trait for automatic error handling.
impl actix_web::ResponseError for AppError {}
