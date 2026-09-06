//! Directory scanner for audio files.
//!
//! Recursively scans directories for supported audio file formats and
//! extracts metadata using the `audiotags` crate which handles MP3 (ID3v2),
//! FLAC/Ogg/WavPack (Vorbis comments), M4A/AAC/ALAC (iTunes metadata),
//! WMA, Opus, and 15+ other formats via a unified API.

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

        // audiotags provides a unified API that handles MP3, FLAC, OGG, M4A, AAC, WMA, etc.
        if let Ok(mut file) = audiotags::TaggableFile::from_path(&path) {
            let tags = file.tags();

            for tag in tags.iter() {
                match tag.as_str() {
                    "TITLE" => title = Some(tag.value().to_string()),
                    "ARTIST" | "ALBUMARTIST" => {
                        if artist.is_none() && tag.as_str() == "ARTIST" {
                            artist = Some(tag.value().to_string());
                        } else if tag.as_str() == "ALBUMARTIST" && album.is_none() {
                            // Store album artist separately (currently using same field)
                        }
                    }
                    "ALBUM" => album = Some(tag.value().to_string()),
                    "GENRE" => genre = Some(tag.value().to_string()),
                    "TRACKNUMBER" | "TRACK" => {
                        if let Ok(num) = tag.value().parse::<u32>() {
                            track_number = Some(num);
                        } else if let Some(pos) = tag.value().find('/') {
                            // Handle "3/12" format — extract just the track number
                            if let Ok(num) = tag.value()[..pos].trim().parse::<u32>() {
                                track_number = Some(num);
                            }
                        }
                    }
                    "DATE" | "YEAR" => {
                        if let Ok(y) = tag.value()[..4].parse::<u16>() {
                            year = Some(y);
                        }
                    }
                    _ => {}
                }
            }

            // Also try extended tags for formats like M4A that use different key names
            if title.is_none() || artist.is_none() || album.is_none() || genre.is_none() {
                for tag in file.extended_tags().iter() {
                    match tag.key().as_str() {
                        "title" => title = Some(tag.value().to_string()),
                        "artist" | "album_artist" => {
                            if artist.is_none() && tag.key() == "artist" {
                                artist = Some(tag.value().to_string());
                            }
                        }
                        "album" => album = Some(tag.value().to_string()),
                        "genre" => genre = Some(tag.value().to_string()),
                        _ => {}
                    }
                }
            }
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
            if path.is_file() && Self::is_supported(&path) {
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
