use anyhow::{Context, Result};
use getrandom::getrandom;
use qrcode::render::svg;
use qrcode::QrCode;
use std::time::{SystemTime, UNIX_EPOCH};

/// Generate a new random TOTP secret (32-byte base32 encoded).
/// Uses RFC4648 alphabet WITHOUT padding to match otpauth's from_base32() expectations.
pub fn generate_totp_secret() -> String {
    let mut bytes = vec![0u8; 32];
    getrandom(&mut bytes).expect("Failed to generate random bytes");

    base32::encode(base32::Alphabet::Rfc4648 { padding: false }, &bytes)
}/// Verify a TOTP token against the provided secret.
/// Supports ±1 step tolerance for clock skew handling.
pub fn verify_totp_token(secret: &str, token: &str) -> Result<bool> {
    let code_num: u32 = token
        .parse()
        .map_err(|_| anyhow::anyhow!("TOTP token must be a numeric string"))?;

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("Time went backwards")?
        .as_secs();

    let period: u64 = 30;

    // Try current time step and ±1 step for clock skew tolerance
    for offset in -1i64..=1i64 {
        let test_time = if offset < 0 {
            timestamp.saturating_sub(period * ((-offset) as u64))
        } else {
            timestamp + (period * offset as u64)
        };

        // Use a fresh TOTP for each time step verification
        if let Some(totp) = otpauth::TOTP::from_base32(secret) {
            let generated = totp.generate(period, test_time);
            if generated == code_num {
                return Ok(true);
            }
        }
    }

    Ok(false)
}

/// Generate an SVG string containing a QR code for TOTP setup.
pub fn generate_qr_code_svg(secret: &str, issuer: &str, account_name: &str) -> Result<String> {
    let otp_uri = format!(
        "otpauth://totp/{}:{}?secret={}&issuer={}&algorithm=SHA1&digits=6&period=30",
        issuer, account_name, secret, issuer
    );

    let qr = QrCode::new(otp_uri.as_bytes())
        .context("Failed to create QR code")?;

    // Render as SVG using the svg::Color renderer (qrcode 0.14 API)
    let svg = qr.render::<svg::Color>().min_dimensions(200, 200).build();

    Ok(svg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn test_generate_totp_secret() {
        let secret = generate_totp_secret();
        assert!(!secret.is_empty());
        // Base32 encoding only contains A-Z and 2-7 (with padding =)
        for c in secret.chars() {
            assert!(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '=');
        }
    }

    #[test]
    fn test_verify_totp_token_with_valid_code() {
        let secret = generate_totp_secret();
        // Generate current TOTP code
        let totp = otpauth::TOTP::from_base32(&secret).unwrap();
        let timestamp = Utc::now().timestamp() as u64;

        let valid_code = totp.generate(30, timestamp);
        let code_str = format!("{:06}", valid_code); // Ensure 6 digits with padding

        assert!(verify_totp_token(&secret, &code_str).unwrap());
    }

    #[test]
    fn test_verify_totp_token_with_invalid_code() {
        let secret = generate_totp_secret();
        assert!(!verify_totp_token(&secret, "000000").unwrap());
    }

    #[test]
    fn test_generate_qr_code_svg() {
        let secret = generate_totp_secret();
        let svg = generate_qr_code_svg(&secret, "MediaServer", "user@example.com").unwrap();
        assert!(svg.starts_with("<?xml"));
        assert!(svg.contains("<svg"));
        // QR code contains the URI as encoded data, not as visible text
        assert!(svg.contains("path") || svg.contains("rect"));
    }

    #[test]
    fn test_totp_token_expires() {
        let secret = generate_totp_secret();
        let totp = otpauth::TOTP::from_base32(&secret).unwrap();

        // Generate code 1 hour ago - should be invalid
        let past_timestamp = Utc::now().timestamp() as u64 - 3600;
        let old_code = format!("{:06}", totp.generate(30, past_timestamp));

        assert!(!verify_totp_token(&secret, &old_code).unwrap());
    }
}
