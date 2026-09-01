//! Authentication state shared across all handlers.

use std::sync::Mutex;

/// Shared authentication state (TOTP secrets, JWT key).
pub struct AuthState {
    /// TOTP user secrets
    pub totp_secrets: Mutex<Vec<(String, String)>>,
}

impl AuthState {
    /// Create new auth state with empty secrets list.
    pub fn new() -> Self {
        Self {
            totp_secrets: Mutex::new(Vec::new()),
        }
    }
}
