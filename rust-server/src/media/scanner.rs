//! Directory scanner for audio files.
//!
//! Recursively scans directories for supported audio file formats and
//! collects file paths for metadata extraction.

use std::path::{Path, PathBuf};

/// File extensions that are considered supported audio formats.
pub const SUPPORTED_EXTENSIONS: &[&str] = &["mp3", "flac", "ogg", "wav", "m4a", "aac", "wma"];

/// Represents a single audio file found during scanning.
#[derive(Debug, Clone)]
pub struct AudioFile {
    pub path: PathBuf,
}

impl AudioFile {
    /// Check if the file has a supported extension.
    fn is_supported(&self) -> bool {
        self.path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| SUPPORTED_EXTENSIONS.contains(&ext))
            .unwrap_or(false)
    }
}

/// Scan a directory recursively and collect all supported audio files.
pub fn scan_directory(dir: &Path) -> Result<Vec<AudioFile>, std::io::Error> {
    let mut files = Vec::new();

    for entry in walkdir::WalkDir::new(dir).into_iter() {
        if let Ok(entry) = entry {
            let path = entry.path().to_path_buf();
            if path.is_file() {
                let audio_file = AudioFile { path };
                if audio_file.is_supported() {
                    files.push(audio_file);
                }
            }
        }
    }

    Ok(files)
}
