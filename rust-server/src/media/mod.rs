pub mod database;
pub mod models;
pub mod scanner;

// Re-exports for easy access
pub use database::MediaDatabase;
pub use models::{MediaItem, MediaItemType, MediaLibrary};
pub use scanner::DirectoryScanner;
