//! Authentication state shared across all handlers.

use std::sync::Mutex;

use super::JwtConfig;

/// Shared authentication state (TOTP secrets, JWT key).
pub struct AuthState {
    /// TOTP user secrets (username → hex-encoded secret)
    pub totp_secrets: Mutex<Vec<(String, String)>>,
    /// JWT configuration for signing/verifying tokens
    pub jwt_config: JwtConfig,
}

impl AuthState {
    /// Create new auth state with empty secrets list.
    pub fn new(jwt_secret: &str, access_expiry_hours: u64, refresh_expiry_hours: u64) -> Self {
        Self {
            totp_secrets: Mutex::new(Vec::new()),
            jwt_config: JwtConfig::new(jwt_secret, access_expiry_hours, refresh_expiry_hours),
        }
    }
}
