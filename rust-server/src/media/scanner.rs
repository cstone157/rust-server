//! Directory scanner for audio files.
//!
//! Recursively scans directories for supported audio file formats and
//! extracts metadata using the `audiotags` crate which handles MP3 (ID3v2),
//! FLAC (Vorbis comments), and M4A (QuickTime/iTunes metadata) natively.

use std::path::{Path, PathBuf};

/// File extensions that are considered supported audio formats.
pub const SUPPORTED_EXTENSIONS: &[&str] = &["mp3", "flac", "ogg", "wav", "m4a", "aac", "wma"];

/// Represents a single audio file found during scanning with extracted metadata.
#[derive(Debug, Clone)]
pub struct AudioFile {
    pub path: PathBuf,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub year: Option<u16>,
    pub track_number: Option<u32>,
}

impl AudioFile {
    /// Check if the file has a supported extension.
    fn is_supported(path: &Path) -> bool {
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| SUPPORTED_EXTENSIONS.contains(&ext))
            .unwrap_or(false)
    }

    /// Extract metadata from an audio file using the `audiotags` crate.
    fn extract_metadata(path: PathBuf) -> Self {
        let mut title = None;
        let mut artist = None;
        let mut album = None;
        let mut genre = None;
        let mut year = None;
        let mut track_number = None;

        // audiotags provides a unified API for MP3 (ID3v2), FLAC, and M4A.
        // OGG, WAV, AAC, WMA files are discovered but may not have metadata extracted.
        if let Ok(tag) = audiotags::Tag::new().read_from_path(&path) {
            title = tag.title().map(|s| s.to_string());
            artist = tag.artist().map(|s| s.to_string());
            album = tag.album_title().map(|s| s.to_string());
            genre = tag.genre().map(|s| s.to_string());

            if let Some(y) = tag.year() {
                year = Some(y as u16);
            }
            track_number = tag.track_number().map(|t| t as u32);
        }

        Self {
            path,
            title: title.map(|s| s.to_string()),
            artist: artist.map(|s| s.to_string()),
            album: album.map(|s| s.to_string()),
            genre: genre.map(|s| s.to_string()),
            year,
            track_number,
        }
    }
}

/// Scan a directory recursively and collect all supported audio files with metadata.
pub fn scan_directory(dir: &Path) -> Result<Vec<AudioFile>, std::io::Error> {
    let mut files = Vec::new();

    for entry in walkdir::WalkDir::new(dir).into_iter() {
        if let Ok(entry) = entry {
            let path = entry.path().to_path_buf();
            if path.is_file() && AudioFile::is_supported(&path) {
                files.push(AudioFile::extract_metadata(path));
            }
        }
    }

    Ok(files)
}

/// Scan multiple directories recursively and return all discovered audio files.
pub fn scan_directories(dirs: &[PathBuf]) -> Result<Vec<AudioFile>, std::io::Error> {
    let mut all_files = Vec::new();

    for dir in dirs {
        if !dir.exists() {
            tracing::warn!("Scan directory does not exist, skipping: {:?}", dir);
            continue;
        }

        match scan_directory(dir) {
            Ok(files) => {
                tracing::info!(
                    "Scanned {:?}: found {} audio file(s)",
                    dir,
                    files.len()
                );
                all_files.extend(files);
            }
            Err(e) => {
                tracing::error!("Failed to scan directory {:?}: {}", dir, e);
            }
        }
    }

    Ok(all_files)
}
