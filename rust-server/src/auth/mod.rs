pub mod jwt;
pub mod totp;

// Re-exports for easy access in route handlers
pub use jwt::{Claims, create_access_token, create_refresh_token, validate_token};
pub use totp::{generate_totp_secret, verify_totp_token, generate_qr_code_svg};
