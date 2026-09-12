pub mod jwt;
pub mod middleware;
pub mod totp;

// Re-exports for easy access in route handlers
pub use jwt::{
    Claims,
    create_access_token,
    create_refresh_token,
    validate_token,
    validate_access_token,
    validate_refresh_token,
    extract_bearer_token,
    get_user_from_header,
    hash_password,
    verify_password,
};
pub use middleware::AuthUser;
pub use totp::{generate_totp_secret, verify_totp_token, generate_qr_code_svg};

