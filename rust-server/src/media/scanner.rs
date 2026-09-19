//! Directory scanner for recursive file discovery and media indexing
//!
//! This module provides:
//! - Recursive directory traversal with `walkdir`
//! - Format filtering for supported audio extensions
//! - Basic metadata extraction (file size, modification time)
//! - Integration with SQLite for caching incremental scan results

use anyhow::{Context, Result};
use chrono::{TimeZone, Utc};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use tokio::fs;
use tracing::{debug, info, warn};
use walkdir::WalkDir;

use crate::media::database::MediaDatabase;
use crate::media::models::MediaItem;

/// Supported audio formats and their file extensions (lowercase)
const SUPPORTED_EXTENSIONS: &[&str] = &["mp3", "flac", "ogg", "wav", "m4a", "aac"];

/// Result of a directory scan operation
#[derive(Debug, Clone)]
pub struct ScanResult {
    /// Total number of files scanned
    pub total_scanned: usize,
    /// Number of media items discovered and cached
    pub media_items_discovered: usize,
    /// Number of new items added to the database
    pub items_added: usize,
    /// Number of existing items updated in the database
    pub items_updated: usize,
    /// Number of items removed (not found on disk anymore)
    pub items_removed: usize,
    /// Files that failed to process
    pub failures: Vec<ScanFailure>,
}

/// Represents a file that could not be processed during scanning
#[derive(Debug, Clone)]
pub struct ScanFailure {
    pub path: PathBuf,
    pub error: String,
}

impl std::fmt::Display for ScanFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Failed to process '{}': {}", self.path.display(), self.error)
    }
}

/// Directory scanner that discovers media files recursively
pub struct DirectoryScanner {
    /// Database connection for caching metadata
    pub db: MediaDatabase,
    /// Directories to scan (configured by user)
    pub scan_directories: Vec<PathBuf>,
}

impl DirectoryScanner {
    /// Create a new directory scanner with the given database and directories to scan
    pub fn new(db: MediaDatabase, scan_directories: Vec<PathBuf>) -> Self {
        Self {
            db,
            scan_directories,
        }
    }

    /// Scan all configured directories and index media files in the database
    ///
    /// Returns a `ScanResult` with summary statistics
    pub async fn scan_all(&self) -> Result<ScanResult> {
        info!(
            directories = ?self.scan_directories,
            "Starting media library scan"
        );

        let mut result = ScanResult {
            total_scanned: 0,
            media_items_discovered: 0,
            items_added: 0,
            items_updated: 0,
            items_removed: 0,
            failures: Vec::new(),
        };

        // Collect all files from configured directories
        for directory in &self.scan_directories {
            if !directory.exists() {
                warn!(directory = ?directory, "Scan directory does not exist, skipping");
                continue;
            }

            match self.scan_directory(directory, &mut result).await {
                Ok(_) => info!(directory = ?directory, "Directory scan completed"),
                Err(e) => warn!(directory = ?directory, error = %e, "Failed to scan directory"),
            }
        }

        // Handle removed items (incremental update)
        result.items_removed = self.remove_missing_items(&mut result)?;

        info!(
            total_scanned = result.total_scanned,
            discovered = result.media_items_discovered,
            added = result.items_added,
            updated = result.items_updated,
            removed = result.items_removed,
            "Media library scan completed"
        );

        Ok(result)
    }

    /// Scan a single directory recursively and process media files
    async fn scan_directory(
        &self,
        root_path: &Path,
        result: &mut ScanResult,
    ) -> Result<()> {
        let root_path = root_path.canonicalize().context("Failed to canonicalize path")?;

        info!(path = ?root_path, "Walking directory tree");

        // Use walkdir for recursive traversal
        for entry in WalkDir::new(&root_path)
            .follow_links(false) // Don't follow symlinks (security)
            .max_depth(20) // Prevent extremely deep traversal
            .min_depth(0)
            .into_iter()
            .filter_map(|e| e.ok()) // Skip errors, we track them separately
        {
            let file_path = entry.path();
            result.total_scanned += 1;

            // Only process files (not directories)
            if !file_path.is_file() {
                continue;
            }

            // Check if file has a supported extension
            if !Self::is_supported_format(file_path) {
                continue;
            }

            result.media_items_discovered += 1;

            // Process this media file
            match self.process_media_file(file_path, result).await {
                Ok(_) => {}
                Err(e) => {
                    let failure = ScanFailure {
                        path: file_path.to_path_buf(),
                        error: e.to_string(),
                    };
                    warn!(path = ?file_path, error = %e, "Failed to process media file");
                    result.failures.push(failure);
                }
            }
        }

        Ok(())
    }

    /// Process a single media file: extract metadata and cache in database
    async fn process_media_file(&self, file_path: &Path, result: &mut ScanResult) -> Result<()> {
        let metadata = fs::metadata(file_path)
            .await
            .with_context(|| format!("Failed to read metadata for {:?}", file_path))?;

        // Extract basic metadata from file system and filename
        let title = Self::extract_title_from_path(file_path);
        let extension = file_path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("unknown")
            .to_lowercase();
        let file_size = metadata.len();

        // Convert SystemTime to DateTime<Utc> for persistence
        let modified_at = Self::system_time_to_datetime(metadata.modified()?);
        let now = Utc::now();

        // Create MediaItem (metadata extraction would be enhanced here)
        let media_item = MediaItem {
            id: uuid::Uuid::new_v4(),
            title,
            file_path: file_path.to_string_lossy().into_owned(),
            file_size,
            duration_secs: None, // TODO: Extract from audio metadata
            format: extension,
            bitrate: None,       // TODO: Extract from audio metadata
            sample_rate: None,   // TODO: Extract from audio metadata
            channels: None,      // TODO: Extract from audio metadata
            album: None,         // TODO: Extract ID3/ Vorbis comments
            artist: None,        // TODO: Extract ID3/Vorbis comments
            genre: None,         // TODO: Extract ID3/Vorbis comments
            track_number: None,  // TODO: Extract ID3/Vorbis comments
            year: None,          // TODO: Extract ID3/Vorbis comments
            artwork_path: None,
            added_at: now,
            modified_at,
        };

        // Upsert into database (handles both insert and update)
        let existing = self.db.find_media_item_by_path(&media_item.file_path)?;

        match existing {
            Some(existing_item) => {
                // Update if file has changed
                if existing_item.modified_at != media_item.modified_at
                    || existing_item.file_size != media_item.file_size
                {
                    self.db.upsert_media_item_with_id(
                        &existing_item.id.to_string(),
                        &media_item.title,
                        &media_item.file_path,
                        media_item.file_size,
                        media_item.duration_secs,
                        &media_item.format,
                        media_item.bitrate,
                        media_item.sample_rate,
                        media_item.channels,
                        &media_item.album,
                        &media_item.artist,
                        &media_item.genre,
                        media_item.track_number,
                        media_item.year,
                        &media_item.artwork_path,
                        now,
                        media_item.modified_at,
                    )?;
                    result.items_updated += 1;
                } else {
                    // No changes needed, don't re-process
                    return Ok(());
                }
            }
            None => {
                // Insert new item with generated ID
                let item_id = media_item.id.to_string();
                self.db.insert_media_item(
                    &item_id,
                    &media_item.title,
                    &media_item.file_path,
                    media_item.file_size,
                    media_item.duration_secs,
                    &media_item.format,
                    media_item.bitrate,
                    media_item.sample_rate,
                    media_item.channels,
                    &media_item.album,
                    &media_item.artist,
                    &media_item.genre,
                    media_item.track_number,
                    media_item.year,
                    &media_item.artwork_path,
                    now,
                    media_item.modified_at,
                )?;
                result.items_added += 1;
            }
        }

        Ok(())
    }

    /// Remove items from the database that no longer exist on disk (incremental update)
    fn remove_missing_items(&self, result: &mut ScanResult) -> Result<usize> {
        let mut removed_count = 0;

        // Get all tracked media items from database
        let all_items = self.db.get_all_media_item_paths()?;

        // Collect paths that exist on disk during this scan
        let mut existing_paths: HashMap<String, ()> = HashMap::new();
        for directory in &self.scan_directories {
            if !directory.exists() {
                continue;
            }

            for entry in WalkDir::new(directory)
                .follow_links(false)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                if entry.path().is_file() && Self::is_supported_format(entry.path()) {
                    existing_paths.insert(
                        entry.path().to_string_lossy().into_owned(),
                        (),
                    );
                }
            }
        }

        // Check each tracked item against discovered files
        for (file_path, _id) in &all_items {
            if !existing_paths.contains_key(file_path.as_str()) {
                // File no longer exists on disk
                match self.db.delete_media_item_by_path(file_path.as_str()) {
                    Ok(_) => {
                        info!(path = %file_path, "Removed missing media item from database");
                        removed_count += 1;
                    }
                    Err(e) => {
                        warn!(path = %file_path, error = %e, "Failed to remove missing media item");
                        result.failures.push(ScanFailure {
                            path: PathBuf::from(file_path.as_str()),
                            error: e.to_string(),
                        });
                    }
                }
            }
        }

        Ok(removed_count)
    }

    /// Check if a file has a supported audio format extension
    fn is_supported_format(path: &Path) -> bool {
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| SUPPORTED_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
            .unwrap_or(false)
    }

    /// Extract a human-readable title from file path
    fn extract_title_from_path(path: &Path) -> String {
        // Use the filename without extension as the title
        path.file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Unknown")
            .to_string()
    }

    /// Convert SystemTime to DateTime<Utc> for database persistence
    fn system_time_to_datetime(time: SystemTime) -> chrono::DateTime<Utc> {
        time.duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| Utc.timestamp(d.as_secs() as i64, d.subsec_nanos()))
            .unwrap_or_else(|_| Utc::now())
    }
}

/// Extract basic metadata from an audio file (stub for future enhancement)
///
/// TODO: Implement actual metadata extraction using crates like:
/// - `id3` for MP3 tags
/// - `flac` and `vorbis-comments` for FLAC/Ogg
/// - `metadata-extractor` or similar
pub fn extract_metadata_from_file(_path: &Path) -> Result<HashMap<String, String>> {
    // Placeholder implementation
    // This would parse ID3 tags (MP3), Vorbis comments (Ogg/FLAC),
    // and iTunes-style metadata (M4A/AAC)

    let mut metadata = HashMap::new();

    debug!(path = ?_path, "Extracting audio metadata (stub implementation)");

    // TODO: Implement actual tag parsing when dependencies are added

    Ok(metadata)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn test_is_supported_format() {
        let mp3 = Path::new("/music/song.mp3");
        let flac = Path::new("/music/album.flac");
        let txt = Path::new("/music/readme.txt");

        assert!(DirectoryScanner::is_supported_format(mp3));
        assert!(DirectoryScanner::is_supported_format(flac));
        assert!(!DirectoryScanner::is_supported_format(txt));
    }

    #[test]
    fn test_extract_title_from_path() {
        let path = Path::new("/music/My Great Song.mp3");
        let title = DirectoryScanner::extract_title_from_path(path);
        assert_eq!(title, "My Great Song");
    }

    #[test]
    fn test_extract_title_from_path_no_extension() {
        let path = Path::new("/music/audio_file");
        let title = DirectoryScanner::extract_title_from_path(path);
        assert_eq!(title, "audio_file");
    }

    #[tokio::test]
    async fn test_scan_with_temp_directory() {
        let temp_dir = TempDir::new().unwrap();
        let db = MediaDatabase::new_in_memory().unwrap();

        // Create some test files
        let mp3_file = temp_dir.path().join("song.mp3");
        File::create(&mp3_file).unwrap();

        let flac_file = temp_dir.path().join("album.flac");
        File::create(&flac_file).unwrap();

        // Create a directory with unsupported format
        let txt_file = temp_dir.path().join("readme.txt");
        File::create(&txt_file).unwrap();

        let scanner = DirectoryScanner::new(db, vec![temp_dir.path().to_path_buf()]);

        let result = scanner.scan_all().await.unwrap();

        assert_eq!(result.media_items_discovered, 2);
        assert_eq!(result.items_added, 2);
        assert_eq!(result.total_scanned, 3); // All files counted
    }

    #[tokio::test]
    async fn test_incremental_scan_removes_missing_files() {
        let temp_dir = TempDir::new().unwrap();
        let db = MediaDatabase::new_in_memory().unwrap();

        // First scan: add files
        let mp3_file = temp_dir.path().join("song.mp3");
        File::create(&mp3_file).unwrap();

        let flac_file = temp_dir.path().join("album.flac");
        File::create(&flac_file).unwrap();

        let scanner = DirectoryScanner::new(db.clone(), vec![temp_dir.path().to_path_buf()]);
        let result1 = scanner.scan_all().unwrap();
        assert_eq!(result1.items_added, 2);

        // Remove one file
        std::fs::remove_file(&flac_file).unwrap();

        // Second scan: should detect removal
        let result2 = scanner.scan_all().unwrap();
        assert_eq!(result2.items_removed, 1);
    }
}
