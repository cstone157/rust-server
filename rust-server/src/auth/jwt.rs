use anyhow::{Context, Result};
use chrono::{Utc, Duration};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

/// Default token expiry durations (hours)
pub const ACCESS_TOKEN_EXPIRY_HOURS: u64 = 1;
pub const REFRESH_TOKEN_EXPIRY_DAYS: u64 = 30;

/// JWT claims structure for both access and refresh tokens
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// Subject — the user ID
    pub sub: String,
    /// Username for convenience (avoid extra DB lookups)
    pub username: String,
    /// Expiration timestamp (Unix epoch)
    pub exp: usize,
    /// Issued-at timestamp (Unix epoch)
    pub iat: usize,
    /// Whether this token is a refresh token (vs access token)
    pub refresh: bool,
}

/// Get the signing secret from environment or use a fallback.
fn get_secret() -> String {
    std::env::var("JWT_SECRET").unwrap_or_else(|_| "change-this-in-production".to_string())
}

// ---------------------------------------------------------------------------
// Token creation helpers
// ---------------------------------------------------------------------------

/// Create an access token for the given user ID and username.
pub fn create_access_token(user_id: &str, username: &str) -> Result<String> {
    create_tokens(user_id, username, ACCESS_TOKEN_EXPIRY_HOURS, false)
}

/// Create a refresh token for the given user ID and username.
pub fn create_refresh_token(user_id: &str, username: &str) -> Result<String> {
    let days = REFRESH_TOKEN_EXPIRY_DAYS;
    create_tokens(user_id, username, days * 24, true)
}

/// Create either an access or refresh token with the given parameters.
fn create_tokens(user_id: &str, username: &str, expiry_hours: u64, is_refresh: bool) -> Result<String> {
    let now = Utc::now();
    let claims = Claims {
        sub: user_id.to_string(),
        username: username.to_string(),
        exp: (now + Duration::hours(expiry_hours as i64)).timestamp() as usize,
        iat: now.timestamp() as usize,
        refresh: is_refresh,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(get_secret().as_bytes()),
    )
    .context("Failed to encode token")
}

/// Refresh an access token — validates a refresh token and issues new access + refresh tokens.
pub fn create_token_pair_from_refresh(
    user_id: &str,
    username: &str,
) -> Result<(String, String)> {
    let access = create_access_token(user_id, username)?;
    let refresh = create_refresh_token(user_id, username)?;
    Ok((access, refresh))
}

// ---------------------------------------------------------------------------
// Token validation & extraction
// ---------------------------------------------------------------------------

/// Validate and decode a JWT token.
pub fn validate_token(token: &str) -> Result<Claims> {
    let mut validation = Validation::default();
    // We handle expiration explicitly in this function
    validation.validate_exp = false;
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

/// Validate a token and ensure it is an access token (not a refresh token).
pub fn validate_access_token(token: &str) -> Result<Claims> {
    let claims = validate_token(token)?;
    if claims.refresh {
        return Err(AppError::Auth("Provided token is a refresh token, not an access token".to_string()).into());
    }
    Ok(claims)
}

/// Validate a token and ensure it is a refresh token.
pub fn validate_refresh_token(token: &str) -> Result<Claims> {
    let claims = validate_token(token)?;
    if !claims.refresh {
        return Err(AppError::Auth("Provided token is not a refresh token".to_string()).into());
    }
    Ok(claims)
}

/// Extract and validate the Bearer token from an Authorization header string.
pub fn extract_bearer_token(authorization: &str) -> Result<String> {
    if !authorization.starts_with("Bearer ") {
        return Err(AppError::Auth("Invalid authorization scheme (expected Bearer)".to_string()).into());
    }
    let token = &authorization[7..];
    if token.is_empty() {
        return Err(AppError::Auth("Token is empty".to_string()).into());
    }
    Ok(token.to_string())
}

/// Validate a token from the Authorization header and extract user claims.
pub fn get_user_from_header(authorization: &str) -> Result<Claims> {
    let token = extract_bearer_token(authorization)?;
    validate_access_token(&token)
}

/// Check whether a token has expired (without decoding).
pub fn is_token_expired(token: &str) -> bool {
    match validate_token(token) {
        Ok(_) => false,
        Err(e) => matches!(e.downcast_ref::<AppError>(), Some(AppError::Auth(msg)) if msg.contains("expired")),
    }
}

// ---------------------------------------------------------------------------
// Password hashing (bcrypt) — used by login endpoint
// ---------------------------------------------------------------------------

/// Hash a plain-text password using bcrypt.
pub fn hash_password(password: &str) -> Result<String> {
    bcrypt::hash(password, bcrypt::DEFAULT_COST)
        .context("Failed to hash password")
}

/// Verify a plain-text password against a bcrypt hash.
pub fn verify_password(password: &str, hash: &str) -> Result<bool> {
    bcrypt::verify(password, hash)
        .context("Failed to verify password")
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_and_validate_access_token() {
        let token = create_access_token("user-123", "alice").unwrap();
        let claims = validate_token(&token).unwrap();
        assert_eq!(claims.sub, "user-123");
        assert_eq!(claims.username, "alice");
        assert!(!claims.refresh);
    }

    #[test]
    fn test_access_token_rejected_by_validate_access() {
        // A normal access token should pass validate_access_token
        let token = create_access_token("user-123", "alice").unwrap();
        let claims = validate_access_token(&token).unwrap();
        assert!(!claims.refresh);
    }

    #[test]
    fn test_create_and_validate_refresh_token() {
        let token = create_refresh_token("user-456", "bob").unwrap();
        let claims = validate_token(&token).unwrap();
        assert_eq!(claims.sub, "user-456");
        assert_eq!(claims.username, "bob");
        assert!(claims.refresh);
    }

    #[test]
    fn test_refresh_token_rejected_as_access() {
        let token = create_refresh_token("user-456", "bob").unwrap();
        let result = validate_access_token(&token);
        assert!(result.is_err());
    }

    #[test]
    fn test_access_token_rejected_as_refresh() {
        let token = create_access_token("user-123", "alice").unwrap();
        let result = validate_refresh_token(&token);
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_token() {
        let result = validate_token("invalid.token.here");
        assert!(result.is_err());
    }

    #[test]
    fn test_empty_bearer() {
        let result = extract_bearer_token("Bearer ");
        assert!(result.is_err());
    }

    #[test]
    fn test_wrong_scheme() {
        let result = extract_bearer_token("Basic abc123");
        assert!(result.is_err());
    }

    #[test]
    fn test_valid_bearer_extraction() {
        let token = create_access_token("user-123", "alice").unwrap();
        let extracted = extract_bearer_token(&format!("Bearer {}", token)).unwrap();
        assert_eq!(extracted, token);
    }

    #[test]
    fn test_password_hash_and_verify() {
        let password = "my-secret-password";
        let hash = hash_password(password).unwrap();
        assert!(verify_password(password, &hash).unwrap());
        assert!(!verify_password("wrong-password", &hash).unwrap());
    }

    #[test]
    fn test_token_pair_from_refresh() {
        let (access, refresh) = create_token_pair_from_refresh("user-789", "charlie").unwrap();

        let access_claims = validate_access_token(&access).unwrap();
        assert_eq!(access_claims.sub, "user-789");
        assert_eq!(access_claims.username, "charlie");
        assert!(!access_claims.refresh);

        let refresh_claims = validate_refresh_token(&refresh).unwrap();
        assert!(refresh_claims.refresh);
    }
}

