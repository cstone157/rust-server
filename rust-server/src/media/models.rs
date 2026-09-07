//! Data models for media items and playlists.
//!
//! Defines structs representing songs, albums, artists, and playlists
//! extracted from audio file metadata.

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Represents a single audio track in the library.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaItem {
    pub id: String,
    pub path: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_secs: Option<u64>,
    pub bitrate: Option<i32>,
    pub sample_rate: Option<i32>,
    pub channels: Option<i16>,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_number: Option<u32>,
    pub file_size_bytes: Option<i64>,
    pub format: Option<String>,
    pub added_at: NaiveDateTime,
}

impl MediaItem {
    /// Generate a new MediaItem from an audio file path.
    pub fn new(path: String) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            path,
            title: None,
            artist: None,
            album: None,
            duration_secs: None,
            bitrate: None,
            sample_rate: None,
            channels: None,
            genre: None,
            year: None,
            track_number: None,
            file_size_bytes: None,
            format: None,
            added_at: chrono::Local::now().naive_local(),
        }
    }
}

/// Represents a playlist of media items.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub item_ids: Vec<String>,
}

impl Playlist {
    /// Create a new empty playlist.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            item_ids: Vec::new(),
        }
    }
}
