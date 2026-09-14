pub mod database;
pub mod models;
pub mod scanner;

// Re-exports for easy access
pub use database::MediaDatabase;
pub use database::MediaItemType;
pub use models::MediaItem;
pub use scanner::DirectoryScanner;
