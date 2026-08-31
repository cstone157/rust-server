//! Authentication module.
//!
//! Provides 2FA (TOTP) user registration, login, and JWT token management.

mod totp;
mod jwt;

pub use totp::*;
pub use jwt::*;
