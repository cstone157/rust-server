//! Media library management.
//!
//! Handles scanning directories for audio files, extracting metadata,
//! and maintaining a searchable database of available media.

mod scanner;
mod models;
mod database;

pub use scanner::*;
pub use models::*;
pub use database::*;
