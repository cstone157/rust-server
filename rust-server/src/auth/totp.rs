//! TOTP (Time-based One-Time Password) generation and verification.
//!
//! Implements RFC 6238 compliant TOTP using the `otpauth` crate for generating
//! secrets, provisioning URIs (for QR codes), and verifying authentication tokens.

use otpauth::TOTP;
use rand::RngCore;

/// Errors specific to TOTP operations.
#[derive(Debug)]
pub enum TotpError {
    /// The token format is invalid (not all digits or wrong length)
    InvalidToken,
    /// TOTP verification failed — the code didn't match
    Mismatch { expected: String, got: String },
}

impl std::fmt::Display for TotpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidToken => write!(f, "invalid token format"),
            Self::Mismatch { expected, got } => {
                write!(f, "TOTP mismatch: expected {}, got {}", expected, got)
            }
        }
    }
}

impl std::error::Error for TotpError {}

/// Configuration for TOTP token generation and verification.
#[derive(Debug, Clone)]
pub struct TotpConfig {
    /// Issuer name displayed in authenticator apps (e.g. "RustMediaServer")
    pub issuer: String,
    /// Account holder identifier (e.g. username) used in the provisioning URI
    pub account_name: String,
    /// Number of digits in the TOTP code (currently fixed at 6 by otpauth v0.5)
    pub digits: u32,
    /// Period in seconds for token validity
    pub period_secs: u64,
    /// Number of steps to allow for clock skew tolerance (±1 period = ±30s)
    pub skew: u32,
}

impl Default for TotpConfig {
    fn default() -> Self {
        Self {
            issuer: "RustMediaServer".to_string(),
            account_name: String::new(),
            digits: 6,
            period_secs: 30,
            skew: 1,
        }
    }
}

impl TotpConfig {
    /// Create a new configuration with the given issuer and account name.
    pub fn new(issuer: &str, account_name: &str) -> Self {
        Self {
            issuer: issuer.to_string(),
            account_name: account_name.to_string(),
            ..Default::default()
        }
    }

    /// Generate a random TOTP secret (32 bytes, base32 encoded = 52 chars).
    pub fn generate_secret(&self) -> Result<String, TotpError> {
        let mut secret_bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut secret_bytes);

        // Convert bytes to a hex string for storage (64 chars)
        Ok(secret_bytes.iter().map(|b| format!("{:02x}", b)).collect())
    }

    /// Create a TOTP instance from a hex-encoded secret string.
    fn make_totp(&self, secret_hex: &str) -> TOTP {
        // Decode hex to bytes, then use as the TOTP secret
        let decoded = hex::decode(secret_hex).unwrap_or_else(|_| secret_hex.as_bytes().to_vec());
        TOTP::from_bytes(&decoded)
    }

    /// Generate the provisioning URI for QR code display.
    ///
    /// Returns a string like: `otpauth://totp/RustMediaServer:johndoe?secret=ABC123&issuer=RustMediaServer`
    pub fn provisioning_uri(&self, secret_hex: &str) -> Result<String, TotpError> {
        let totp = self.make_totp(secret_hex);
        // The label can be the username; issuer is our app name
        Ok(totp.to_uri(&self.account_name, &self.issuer))
    }

    /// Verify a TOTP code at a given timestamp against the stored secret.
    ///
    /// Checks the given time window plus ±`skew` periods to tolerate clock drift.
    fn verify_at_timestamp(&self, secret_hex: &str, token: &str, timestamp: u64) -> bool {
        let totp = self.make_totp(secret_hex);
        let code = match token.parse::<u32>() {
            Ok(c) => c,
            Err(_) => return false,
        };

        let period_secs = self.period_secs;

        // Check ±skew periods by comparing at raw timestamps.
        // The TOTP library internally computes counter = timestamp / period_secs.
        for offset in 0..=self.skew {
            // Past window: subtract offset * period from the original timestamp
            let past_time = timestamp.saturating_sub(u64::from(offset) * period_secs);
            if totp.verify(code, period_secs, past_time) {
                return true;
            }
            // Future window: add offset * period to the original timestamp
            if offset > 0 {
                let future_time = timestamp + u64::from(offset) * period_secs;
                if totp.verify(code, period_secs, future_time) {
                    return true;
                }
            }
        }
        false
    }

    /// Verify a TOTP token against the stored secret using the current system time.
    pub fn verify_token(&self, secret_hex: &str, token: &str) -> Result<bool, TotpError> {
        if token.len() != 6 || !token.chars().all(|c| c.is_ascii_digit()) {
            return Ok(false);
        }

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| TotpError::InvalidToken)?
            .as_secs();

        Ok(self.verify_at_timestamp(secret_hex, token, now))
    }

    /// Generate a TOTP code at a given timestamp (for testing/debugging).
    pub fn generate_code_at(&self, secret_hex: &str, timestamp: u64) -> Result<String, TotpError> {
        let totp = self.make_totp(secret_hex);
        Ok(totp.generate(self.period_secs, timestamp).to_string())
    }

    /// Generate a TOTP code at the current time (for testing/debugging).
    pub fn generate_current_code(&self, secret_hex: &str) -> Result<String, TotpError> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| TotpError::InvalidToken)?
            .as_secs();
        self.generate_code_at(secret_hex, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_secret_generation() {
        let config = TotpConfig::new("TestIssuer", "test@example.com");
        let secret1 = config.generate_secret().unwrap();
        let secret2 = config.generate_secret().unwrap();

        // Secrets should be 64 hex characters (32 bytes)
        assert_eq!(secret1.len(), 64);
        assert_eq!(secret2.len(), 64);

        // Two generated secrets should be different
        assert_ne!(secret1, secret2);
    }

    #[test]
    fn test_provisioning_uri() {
        let config = TotpConfig::new("TestIssuer", "test@example.com");
        let secret = config.generate_secret().unwrap();
        let uri = config.provisioning_uri(&secret).unwrap();

        assert!(uri.starts_with("otpauth://totp/"));
        assert!(uri.contains("TestIssuer"));
    }

    #[test]
    fn test_verify_token_valid() {
        let config = TotpConfig::new("TestIssuer", "test@example.com");
        let secret = config.generate_secret().unwrap();

        // Use a fixed timestamp for deterministic testing
        let timestamp = 1700000000u64;

        // Generate code at that timestamp
        let token = config.generate_code_at(&secret, timestamp).unwrap();

        // Verify using the same timestamp should succeed
        assert!(config.verify_at_timestamp(&secret, &token, timestamp));

        // Same TOTP period (within ±15s of start) → same counter → valid
        assert!(config.verify_at_timestamp(&secret, &token, timestamp + 10)); // still counter 56666666
        assert!(config.verify_at_timestamp(&secret, &token, timestamp - 10)); // still counter 56666666

        // Adjacent periods (±1 offset from current) → within skew of 1 → valid
        assert!(config.verify_at_timestamp(&secret, &token, timestamp + 20)); // counter 56666667, past=56666667-30→matches 56666666
        assert!(config.verify_at_timestamp(&secret, &token, timestamp - 20)); // counter 56666665, future=56666665+30→matches 56666666

        // Outside skew (≥2 periods away) → should fail
        assert!(!config.verify_at_timestamp(&secret, &token, timestamp + 90));    // counter 56666669, 3 periods ahead
        assert!(!config.verify_at_timestamp(&secret, &token, timestamp - 90));    // counter 56666663, 3 periods behind
    }

    #[test]
    fn test_verify_token_invalid() {
        let config = TotpConfig::new("TestIssuer", "test@example.com");
        let secret = config.generate_secret().unwrap();

        // Random token should fail verification
        assert!(!config.verify_token(&secret, "000000").unwrap());
    }

    #[test]
    fn test_verify_token_wrong_format() {
        let config = TotpConfig::new("TestIssuer", "test@example.com");
        let secret = config.generate_secret().unwrap();

        // Non-numeric or wrong-length token should fail early
        assert!(!config.verify_token(&secret, "abcdef").unwrap());
        assert!(!config.verify_token(&secret, "1234567").unwrap());
    }
}
