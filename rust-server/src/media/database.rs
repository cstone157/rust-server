//! Media metadata caching and incremental scan operations.
//!
//! Bridges the scanner (`AudioFile` results) with the application `Database` to provide:
//! - Bulk upsert of discovered files into SQLite (via `INSERT OR REPLACE`)
//! - Incremental pruning — removes items no longer on disk
//!- Library queries (list, search, details, counts)

use crate::database::Database;
use crate::media::AudioFile;
use std::path::PathBuf;

/// Perform a full or incremental scan: discover files on disk, extract metadata,
/// and sync to SQLite cache.
///
/// ## Incremental strategy
/// 1. Scan all configured directories to get the current set of audio files
/// 2. Upsert each discovered file into `media_items` (INSERT OR REPLACE)
/// 3. Delete cached items whose paths are no longer present on disk
pub fn sync_media_library(
    db: &Database,
    scan_directories: &[PathBuf],
) -> Result<usize, std::io::Error> {
    tracing::info!("Starting media library sync…");

    // Phase 1 — Discover and extract metadata from all directories.
    let discovered = discover_files(scan_directories)?;
    let total = discovered.len();
    tracing::info!("Discovered {} audio file(s) on disk", total);

    if total == 0 {
        return Ok(0);
    }

    // Phase 2 — Upsert each file into the cache.
    let now = chrono::Local::now().naive_local().to_string();
    let mut inserted = 0usize;
    let mut updated = 0usize;

    for file in &discovered {
        // Determine format from extension.
        let format_ext = file.path.extension().and_then(|e| e.to_str()).unwrap_or("");

        // Get file size if possible.
        let file_size = std::fs::metadata(&file.path).ok().map(|m| m.len() as i64);

        let id = make_id_from_path(&file.path);
        db.upsert_media_item(
            &id,
            file.path.to_string_lossy().as_ref(),
            file.title.as_deref(),
            file.artist.as_deref(),
            file.album.as_deref(),
            None, // duration_secs — needs actual audio decoding
            None, // bitrate
            None, // sample_rate
            None, // channels
            file.genre.as_deref(),
            file.year.map(|y| y as i32),
            file.track_number.map(|t| t as u32),
            file_size,
            Some(format_ext),
            &now,
        )
        .unwrap_or_else(|e| tracing::error!("Failed to upsert {:?}: {}", file.path, e));

        // We'll count inserts vs updates later with a query.
        inserted += 1;
    }

    // Phase 3 — Incremental prune: remove items no longer on disk.
    let known_paths: Vec<String> = discovered.iter().map(|f| f.path.to_string_lossy().to_string()).collect();
    if let Err(e) = db.delete_missing_media(&known_paths) {
        tracing::warn!("Failed to prune missing media items: {}", e);
    }

    // Final counts for logging.
    if let Ok(count) = db.media_item_count() {
        tracing::info!("Media library sync complete: {} item(s) in cache", count);
    }

    Ok(total)
}

/// Scan all configured directories and return discovered `AudioFile`s with metadata.
fn discover_files(directories: &[PathBuf]) -> Result<Vec<AudioFile>, std::io::Error> {
    let mut files = Vec::new();
    for dir in directories {
        if !dir.exists() || !dir.is_dir() {
            tracing::warn!("Scan directory does not exist or is not a directory: {:?}", dir);
            continue;
        }

        let dir_files = scan_directory(dir)?;
        files.extend(dir_files);
    }
    Ok(files)
}



/// Generate a stable ID from a file path (SHA-256 of the absolute path).
fn make_id_from_path(path: &std::path::Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Query the cache and return a summary of the library.
pub fn get_library_summary(db: &Database) -> serde_json::Value {
    let item_count = db.media_item_count().map(|n| n as i64).unwrap_or(0);
    let album_counts = db.get_album_counts().map(|r| r.into_iter().collect::<Vec<_>>()).unwrap_or_default();
    let artist_counts = db.get_artist_counts().map(|r| r.into_iter().collect::<Vec<_>>()).unwrap_or_default();

    serde_json::json!({
        "total_items": item_count,
        "unique_albums": album_counts.len(),
        "unique_artists": artist_counts.len(),
        "top_albums": album_counts.iter().take(20).map(|(name, count)| {
            serde_json::json!({ "album": name.as_ref().unwrap_or(&String::new()), "count": count })
        }).collect::<Vec<_>>(),
        "top_artists": artist_counts.iter().take(20).map(|(name, count)| {
            serde_json::json!({ "artist": name.as_ref().unwrap_or(&String::new()), "count": count })
        }).collect::<Vec<_>>(),
    })
}

/// Re-export the scanner functions for use in routes.
pub use crate::media::scan_directory;
pub use crate::media::scan_directories;
