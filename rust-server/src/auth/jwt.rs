//! JWT token management for session authentication.
//!
//! Provides access token creation/validation and refresh token rotation
//! using the `jsonwebtoken` crate with HS256 signing.

use actix_web::HttpResponse;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, TokenData, Validation};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// JWT errors that can occur during token operations.
#[derive(Debug, Error)]
pub enum JwtError {
    /// Token encoding/decoding error from the jsonwebtoken crate.
    #[error("JWT operation failed: {0}")]
    JsonWebToken(#[from] jsonwebtoken::errors::Error),

    /// Missing or malformed authorization header.
    #[error("missing or malformed authorization header")]
    AuthorizationHeaderError,
}

/// Claims stored in an access token (short-lived).
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct JwtClaims {
    /// Unique token ID for rotation tracking.
    pub jti: String,
    /// Username / subject identifier.
    pub sub: String,
    /// Token issuance timestamp (Unix epoch seconds).
    pub iat: u64,
    /// Token expiration timestamp (Unix epoch seconds).
    pub exp: u64,
    /// Internal token type flag (0 = access, 1 = refresh).
    pub typ: u8,
}

/// Access+refresh token pair returned after login.
#[derive(Debug, Serialize)]
pub struct TokenPair {
    /// Short-lived access token for API authentication.
    pub access_token: String,
    /// Long-lived refresh token for obtaining new access tokens.
    pub refresh_token: String,
    /// Token type (always "Bearer" for this server).
    pub token_type: String,
    /// Access token expiry in seconds.
    pub expires_in: u64,
}

/// Shared JWT configuration used by all handlers.
#[derive(Debug, Clone)]
pub struct JwtConfig {
    /// HMAC-SHA256 signing secret (at least 256 bits recommended).
    pub secret: String,
    /// Access token lifetime in hours.
    pub access_expiry_hours: u64,
    /// Refresh token lifetime in hours.
    pub refresh_expiry_hours: u64,
}

impl Default for JwtConfig {
    fn default() -> Self {
        Self {
            secret: Uuid::new_v4().to_string(),
            access_expiry_hours: 1,
            refresh_expiry_hours: 168,
        }
    }
}

impl JwtConfig {
    /// Create a JWT configuration from auth settings.
    pub fn new(secret: &str, access_expiry_hours: u64, refresh_expiry_hours: u64) -> Self {
        Self {
            secret: secret.to_string(),
            access_expiry_hours: access_expiry_hours.max(1),
            refresh_expiry_hours: refresh_expiry_hours.max(1),
        }
    }

    fn encoding_key(&self) -> EncodingKey {
        EncodingKey::from_secret(self.secret.as_bytes())
    }

    fn decoding_key(&self) -> DecodingKey {
        DecodingKey::from_secret(self.secret.as_bytes())
    }

    /// Create a new access token for the given username.
    pub fn create_access_token(&self, username: &str) -> Result<String, JwtError> {
        let now = jsonwebtoken::get_current_timestamp();
        let claims = JwtClaims {
            jti: Uuid::new_v4().to_string(),
            sub: username.to_string(),
            iat: now,
            exp: now + self.access_expiry_hours * 3600,
            typ: 0,
        };
        Ok(encode(&Header::default(), &claims, &self.encoding_key())?)
    }

    /// Create a new refresh token for the given username.
    pub fn create_refresh_token(&self, username: &str) -> Result<String, JwtError> {
        let now = jsonwebtoken::get_current_timestamp();
        let claims = JwtClaims {
            jti: Uuid::new_v4().to_string(),
            sub: username.to_string(),
            iat: now,
            exp: now + self.refresh_expiry_hours * 3600,
            typ: 1,
        };
        Ok(encode(&Header::default(), &claims, &self.encoding_key())?)
    }

    /// Create a full token pair (access + refresh) for the given username.
    pub fn create_token_pair(&self, username: &str) -> Result<TokenPair, JwtError> {
        let access_token = self.create_access_token(username)?;
        let refresh_token = self.create_refresh_token(username)?;

        Ok(TokenPair {
            access_token,
            refresh_token,
            token_type: "Bearer".to_string(),
            expires_in: self.access_expiry_hours * 3600,
        })
    }

    /// Validate an access token and return its claims.
    pub fn validate_access_token(&self, token: &str) -> Result<TokenData<JwtClaims>, JwtError> {
        let mut validation = Validation::new(jsonwebtoken::Algorithm::HS256);
        validation.leeway = 30;
        validation.set_required_spec_claims(&["exp", "sub", "jti"]);

        Ok(decode::<JwtClaims>(token, &self.decoding_key(), &validation)?)
    }

    /// Validate a refresh token and return its claims.
    pub fn validate_refresh_token(&self, token: &str) -> Result<TokenData<JwtClaims>, JwtError> {
        let mut validation = Validation::new(jsonwebtoken::Algorithm::HS256);
        validation.leeway = 30;
        validation.set_required_spec_claims(&["exp", "sub", "jti", "typ"]);

        Ok(decode::<JwtClaims>(token, &self.decoding_key(), &validation)?)
    }

    /// Extract the username (subject) from an access token.
    pub fn extract_username(&self, token: &str) -> Result<String, JwtError> {
        let data = self.validate_access_token(token)?;
        Ok(data.claims.sub)
    }

    /// Parse the authorization header "Bearer <token>" and return the token string.
    pub fn extract_bearer_token(header_value: &str) -> Result<&str, JwtError> {
        if header_value.starts_with("Bearer ") {
            Ok(&header_value[7..])
        } else {
            Err(JwtError::AuthorizationHeaderError)
        }
    }
}

/// Extract the Bearer token from an Actix-web request head.
pub fn extract_auth_token(head: &actix_web::http::request::Head) -> Result<String, HttpResponse> {
    let auth_header = head
        .headers
        .get("authorization")
        .ok_or_else(|| {
            HttpResponse::Unauthorized().json(serde_json::json!({
                "error": "missing_authorization",
                "message": "Authorization header is required. Use: Bearer <token>",
            }))
        })?
        .to_str()
        .map_err(|_| {
            HttpResponse::Unauthorized().json(serde_json::json!({
                "error": "invalid_authorization",
                "message": "Authorization header must be a valid ASCII string",
            }))
        })?;

    JwtConfig::extract_bearer_token(auth_header)
        .map(|t| t.to_string())
        .map_err(|_| {
            HttpResponse::Unauthorized().json(serde_json::json!({
                "error": "invalid_authorization_format",
                "message": "Authorization header must be in format: Bearer <token>",
            }))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_config() -> JwtConfig {
        JwtConfig::new("test-secret-for-unit-tests-only", 1, 168)
    }

    #[test]
    fn test_create_and_validate_access_token() {
        let config = make_config();
        let token = config.create_access_token("testuser").unwrap();
        let data = config.validate_access_token(&token).unwrap();
        assert_eq!(data.claims.sub, "testuser");
        assert_eq!(data.claims.typ, 0);
        assert!(!data.claims.jti.is_empty());
    }

    #[test]
    fn test_create_and_validate_refresh_token() {
        let config = make_config();
        let token = config.create_refresh_token("testuser").unwrap();
        let data = config.validate_refresh_token(&token).unwrap();
        assert_eq!(data.claims.sub, "testuser");
        assert_eq!(data.claims.typ, 1);
    }

    #[test]
    fn test_create_token_pair() {
        let config = make_config();
        let pair = config.create_token_pair("alice").unwrap();
        assert!(!pair.access_token.is_empty());
        assert!(!pair.refresh_token.is_empty());
        assert_eq!(pair.token_type, "Bearer");
        assert_eq!(pair.expires_in, 3600);
    }

    #[test]
    fn test_access_token_different_from_refresh() {
        let config = make_config();
        let pair = config.create_token_pair("bob").unwrap();
        assert_ne!(pair.access_token, pair.refresh_token);
    }

    #[test]
    fn test_validate_access_rejects_refresh() {
        let config = make_config();
        let refresh = config.create_refresh_token("user").unwrap();
        assert!(config.validate_access_token(&refresh).is_err());
    }

    #[test]
    fn test_validate_refresh_rejects_access() {
        let config = make_config();
        let access = config.create_access_token("user").unwrap();
        assert!(config.validate_refresh_token(&access).is_err());
    }

    #[test]
    fn test_extract_username() {
        let config = make_config();
        let token = config.create_access_token("charlie").unwrap();
        assert_eq!(config.extract_username(&token).unwrap(), "charlie");
    }

    #[test]
    fn test_extract_bearer_token_valid() {
        assert_eq!(JwtConfig::extract_bearer_token("Bearer my-token-here").unwrap(), "my-token-here");
    }

    #[test]
    fn test_extract_bearer_token_invalid_format() {
        assert!(JwtConfig::extract_bearer_token("Basic my-token-here").is_err());
    }

    #[test]
    fn test_tampered_token_rejected() {
        let config = make_config();
        let mut token = config.create_access_token("user").unwrap();
        // Tamper with a character in the payload
        if let Some(pos) = token.rfind('.') {
            let bytes: Vec<u8> = token.as_bytes().to_vec();
            let tampered_pos = pos + 1;
            if tampered_pos < bytes.len() {
                let mut new_bytes = bytes.clone();
                new_bytes[tampered_pos] = (new_bytes[tampered_pos].wrapping_add(1)) % 256;
                token = String::from_utf8(new_bytes).unwrap();
            }
        }
        assert!(config.validate_access_token(&token).is_err());
    }

    #[test]
    fn test_unique_jti_per_token() {
        let config = make_config();
        let d1 = config.create_access_token("user").unwrap();
        let t2 = config.create_access_token("user").unwrap();
        let d2 = config.validate_access_token(&t2).unwrap();
        assert_ne!(d1.claims.jti, d2.claims.jti);
    }
}
