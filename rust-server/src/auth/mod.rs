//! Authentication module.
//!
//! Provides 2FA (TOTP) user registration, login, and JWT token management.

mod state;
pub mod routes;

pub use state::*;
