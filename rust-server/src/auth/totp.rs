//! TOTP (Time-based One-Time Password) implementation.
//!
//! Handles generation, provisioning (QR codes), and verification of TOTP tokens.

use std::sync::Mutex;

/// Manages TOTP state across requests.
pub struct TotpState {
    /// Secret keys for registered users: username -> secret
    pub secrets: Mutex<Vec<(String, String)>>,
}

impl TotpState {
    /// Create a new empty TOTP state manager.
    pub fn new() -> Self {
        Self {
            secrets: Mutex::new(Vec::new()),
        }
    }
}
