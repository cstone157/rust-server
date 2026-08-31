//! JWT token management.
//!
//! Handles creation, validation, and refresh of JSON Web Tokens.

use std::sync::Mutex;

/// Manages JWT signing state.
pub struct JwtState {
    /// Secret key for signing tokens
    pub secret: Mutex<String>,
}

impl JwtState {
    /// Create a new JWT state manager with a random secret.
    pub fn new() -> Self {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let secret: String = (0..32)
            .map(|_| rng.sample(rand::distributions::Alphanumeric) as char)
            .collect();

        Self {
            secret: Mutex::new(secret),
        }
    }
}
