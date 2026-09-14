use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};

/// User account for authentication
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub email: Option<String>,
    pub password_hash: String,
    pub totp_secret: Option<String>,
    pub totp_verified: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Media item (song, album, playlist, etc.)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaItem {
    pub id: Uuid,
    pub title: String,
    pub file_path: String,
    pub file_size: u64,
    pub duration_secs: Option<i64>,
    pub format: String,
    pub bitrate: Option<i32>,
    pub sample_rate: Option<i32>,
    pub channels: Option<i32>,
    pub album: Option<String>,
    pub artist: Option<String>,
    pub genre: Option<String>,
    pub track_number: Option<i32>,
    pub year: Option<i32>,
    pub artwork_path: Option<String>,
    pub added_at: DateTime<Utc>,
    pub modified_at: DateTime<Utc>,
}

/// Raw metadata extracted from audio file tags and properties
#[derive(Debug, Clone, Default)]
pub struct MediaMetadata {
    pub duration_secs: Option<i64>,
    pub bitrate: Option<i32>,
    pub sample_rate: Option<i32>,
    pub channels: Option<i32>,
    pub album: Option<String>,
    pub artist: Option<String>,
    pub title: Option<String>,
    pub genre: Option<String>,
    pub track_number: Option<i32>,
    pub year: Option<i32>,
    pub has_artwork: bool,
}

/// Playlist collection
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub owner_id: Uuid,
    pub item_count: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Audio queue item (tracks to be played)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueItem {
    pub id: Uuid,
    pub media_id: Uuid,
    pub position: i32,
    pub added_by: Option<Uuid>,
    pub added_at: DateTime<Utc>,
}

/// Playback state persisted to database
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackState {
    pub key: String,  // unique identifier for the session
    pub value: String,  // JSON-serialized state
    pub updated_at: DateTime<Utc>,
}

impl User {
    /// Create a new user with current timestamp
    pub fn new(username: String, password_hash: String) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            username,
            email: None,
            password_hash,
            totp_secret: None,
            totp_verified: false,
            created_at: now,
            updated_at: now,
        }
    }
}

impl MediaItem {
    /// Create a new media item with current timestamp
    pub fn new(title: String, file_path: String, file_size: u64, format: String) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            title,
            file_path,
            file_size,
            duration_secs: None,
            format,
            bitrate: None,
            sample_rate: None,
            channels: None,
            album: None,
            artist: None,
            genre: None,
            track_number: None,
            year: None,
            artwork_path: None,
            added_at: now,
            modified_at: now,
        }
    }

    /// Check if file is a supported audio format
    pub fn is_supported_format(&self) -> bool {
        matches!(
            self.format.to_lowercase().as_str(),
            "mp3" | "flac" | "ogg" | "wav" | "m4a" | "aac" | "wma"
        )
    }
}

impl Playlist {
    /// Create a new playlist with current timestamp
    pub fn new(name: String, owner_id: Uuid) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            name,
            description: None,
            owner_id,
            item_count: 0,
            created_at: now,
            updated_at: now,
        }
    }
}
