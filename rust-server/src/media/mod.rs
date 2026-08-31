//! Media library management.
//!
//! Handles scanning directories for audio files, extracting metadata,
//! and maintaining a searchable database of available media.

mod scanner;
mod models;
mod database;
pub mod routes;

pub use scanner::*;
pub use models::*;
pub use database::*;
pub use routes::*;

/// Shared state for the media module.
pub struct MediaState {
    /// Directories to scan for audio files
    pub scan_directories: Vec<std::path::PathBuf>,
}

impl MediaState {
    pub fn new(scan_directories: Vec<std::path::PathBuf>) -> Self {
        Self { scan_directories }
    }
}
