//! Authentication module.
//!
//! Provides 2FA (TOTP) user registration, login, and JWT token management.

mod state;
mod totp;
pub mod qr;
pub mod routes;

pub use state::*;
pub use totp::*;
