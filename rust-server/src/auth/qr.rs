//! QR code generation for TOTP provisioning URIs.
//!
//! Renders QR codes as inline SVG strings suitable for embedding in HTML responses.

use super::TotpConfig;
use qr_code::types::QrError as QrCodeCrateError;
use qr_code::{EcLevel, QrCode};
use thiserror::Error;

/// Errors that can occur during QR code generation.
#[derive(Debug, Error)]
pub enum QrError {
    /// The input data is too large to encode in a QR code.
    #[error("data too long for QR code: {0}")]
    TooLong(String),

    /// General encoding error from the qr_code crate.
    #[error("QR code encoding failed: {0}")]
    EncodingFailed(String),
}

impl From<QrCodeCrateError> for QrError {
    fn from(err: QrCodeCrateError) -> Self {
        QrError::EncodingFailed(err.to_string())
    }
}

/// Generate an inline SVG string for the given data (typically a TOTP provisioning URI).
///
/// The SVG includes a quiet zone (border) of 4 modules and scales to fit within
/// the specified pixel dimensions.
pub fn generate_svg(data: &str, size_px: u32) -> Result<String, QrError> {
    let code = QrCode::with_error_correction_level(data.as_bytes(), EcLevel::M)?;

    let width = code.width() as u32; // modules per side (e.g., 25 for version 2)
    let border = 4u32; // quiet zone modules on each side
    let total_modules = width + 2 * border;

    // Calculate module size to fit within the target pixel dimensions
    let module_px = (size_px / total_modules).max(1);
    let actual_size = total_modules * module_px;

    let mut svg = String::with_capacity(actual_size as usize * 8);
    svg.push_str(&format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><svg xmlns="http://www.w3.org/2000/svg" width="{actual_size}" height="{actual_size}" viewBox="0 0 {actual_size} {actual_size}">"#
    ));

    // Background (white)
    svg.push_str(&format!("<rect width=\"{actual_size}\" height=\"{actual_size}\" fill=\"#ffffff\"/>"));

    // Draw dark modules
    let flat = code.to_vec();
    for y in 0..width {
        for x in 0..width {
            if flat[(y * width + x) as usize] {
                let px_x = (x + border) * module_px;
                let px_y = (y + border) * module_px;
                svg.push_str(&format!(
                    "<rect x=\"{px_x}\" y=\"{px_y}\" width=\"{module_px}\" height=\"{module_px}\" fill=\"#000000\"/>"
                ));
            }
        }
    }

    svg.push_str("</svg>");
    Ok(svg)
}

/// Generate a QR code SVG for the TOTP provisioning URI at a given pixel size.
pub fn generate_totp_svg(issuer: &str, account_name: &str, secret_hex: &str, size_px: u32) -> Result<String, QrError> {
    let config = TotpConfig::new(issuer, account_name);
    let uri = config.provisioning_uri(secret_hex).map_err(|e| QrError::EncodingFailed(e.to_string()))?;
    generate_svg(&uri, size_px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_svg_basic() {
        let config = TotpConfig::new("TestIssuer", "test@example.com");
        let secret = config.generate_secret().unwrap();
        let svg = generate_totp_svg("TestIssuer", "test@example.com", &secret, 256).unwrap();

        assert!(svg.starts_with("<?xml version"));
        assert!(svg.contains("<svg xmlns"));
        assert!(svg.contains("fill=\"#000000\""));
        assert!(svg.ends_with("</svg>"));
    }

    #[test]
    fn test_generate_svg_different_sizes() {
        let config = TotpConfig::new("TestIssuer", "test@example.com");
        let secret = config.generate_secret().unwrap();

        // Different sizes should produce valid SVGs of different widths
        let svg_small = generate_totp_svg("TestIssuer", "test@example.com", &secret, 128).unwrap();
        let svg_large = generate_totp_svg("TestIssuer", "test@example.com", &secret, 512).unwrap();

        // Extract width values from viewBox attribute
        let small_width: u32 = svg_small
            .split("viewBox=\"0 0 ")
            .nth(1)
            .and_then(|s| s.split(' ').next())
            .and_then(|s| s.trim_end_matches('"').parse().ok())
            .unwrap();
        let large_width: u32 = svg_large
            .split("viewBox=\"0 0 ")
            .nth(1)
            .and_then(|s| s.split(' ').next())
            .and_then(|s| s.trim_end_matches('"').parse().ok())
            .unwrap();

        // Larger target size should produce larger SVG (or at least equal due to module rounding)
        assert!(large_width >= small_width);
    }

    #[test]
    fn test_generate_svg_unique_per_secret() {
        let config = TotpConfig::new("TestIssuer", "test@example.com");
        let secret1 = config.generate_secret().unwrap();
        let secret2 = config.generate_secret().unwrap();

        let svg1 = generate_totp_svg("TestIssuer", "test@example.com", &secret1, 256).unwrap();
        let svg2 = generate_totp_svg("TestIssuer", "test@example.com", &secret2, 256).unwrap();

        // Different secrets should produce different SVGs
        assert_ne!(svg1, svg2);
    }
}
