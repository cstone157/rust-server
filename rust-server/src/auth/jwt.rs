use anyhow::{Context, Result};
use chrono::{Utc, Duration};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

/// JWT claims structure for token validation
#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
    pub iat: usize,
    pub refresh: bool,
}

/// Get the signing secret from environment or use a fallback.
fn get_secret() -> String {
    std::env::var("JWT_SECRET").unwrap_or_else(|_| "change-this-in-production".to_string())
}

/// Create an access token for the given user ID with default 1h expiry.
pub fn create_access_token(user_id: &str, expiry_hours: u64) -> Result<String> {
    let now = Utc::now();
    let claims = Claims {
        sub: user_id.to_string(),
        exp: (now + Duration::hours(expiry_hours as i64)).timestamp() as usize,
        iat: now.timestamp() as usize,
        refresh: false,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(get_secret().as_bytes()),
    )
    .context("Failed to encode access token")
}

/// Create a refresh token for the given user ID with default 7d expiry.
pub fn create_refresh_token(user_id: &str, expiry_hours: u64) -> Result<String> {
    let now = Utc::now();
    let claims = Claims {
        sub: user_id.to_string(),
        exp: (now + Duration::hours(expiry_hours as i64)).timestamp() as usize,
        iat: now.timestamp() as usize,
        refresh: true,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(get_secret().as_bytes()),
    )
    .context("Failed to encode refresh token")
}

/// Validate and decode a JWT token.
pub fn validate_token(token: &str) -> Result<Claims> {
    let mut validation = Validation::default();
    validation.validate_exp = false; // We handle expiration explicitly
    validation.set_issuer(&["MediaServer"]);
    validation.set_audience(&["rust-server"]);

    let data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(get_secret().as_bytes()),
        &validation,
    )
    .context("Failed to decode token")?;

    // Check expiration explicitly
    if data.claims.exp < Utc::now().timestamp() as usize {
        return Err(AppError::Auth("Token has expired".to_string()).into());
    }

    Ok(data.claims)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_and_validate_access_token() {
        let token = create_access_token("user-123", 1).unwrap();
        let claims = validate_token(&token).unwrap();
        assert_eq!(claims.sub, "user-123");
        assert!(!claims.refresh);
    }

    #[test]
    fn test_create_and_validate_refresh_token() {
        let token = create_refresh_token("user-456", 168).unwrap();
        let claims = validate_token(&token).unwrap();
        assert_eq!(claims.sub, "user-456");
        assert!(claims.refresh);
    }

    #[test]
    fn test_invalid_token() {
        let result = validate_token("invalid.token.here");
        assert!(result.is_err());
    }
}

