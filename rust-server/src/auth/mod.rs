//! Authentication module.
//!
//! Provides 2FA (TOTP) user registration, login, JWT token management, and QR code generation.

mod jwt;
mod middleware;
mod state;
mod totp;
pub mod qr;
pub mod routes;

pub use jwt::*;
pub use middleware::*;
pub use state::*;
pub use totp::*;
