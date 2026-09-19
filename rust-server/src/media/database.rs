use rusqlite::{Connection, Result as SqlResult, params};
use std::sync::Arc;
use tracing::{info, warn, debug};
use chrono::{DateTime, Utc as ChronoUtc};
use uuid::Uuid;
pub use super::models::{User, MediaItem, Playlist, QueueItem, PlaybackState};

/// SQL schema for the database — all tables created in one migration
const SCHEMA_SQL: &str = r#"
-- Users table with authentication data
CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    username TEXT UNIQUE NOT NULL,
    email TEXT,
    password_hash TEXT NOT NULL,
    totp_secret TEXT,
    totp_verified INTEGER DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Media items table with full metadata support
CREATE TABLE IF NOT EXISTS media_items (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    file_path TEXT UNIQUE NOT NULL,
    file_size INTEGER NOT NULL,
    duration_secs INTEGER,
    format TEXT NOT NULL,
    bitrate INTEGER,
    sample_rate INTEGER,
    channels INTEGER,
    album TEXT,
    artist TEXT,
    genre TEXT,
    track_number INTEGER,
    year INTEGER,
    artwork_path TEXT,
    added_at TEXT NOT NULL,
    modified_at TEXT NOT NULL
);

-- Playlists table
CREATE TABLE IF NOT EXISTS playlists (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT,
    owner_id TEXT NOT NULL,
    item_count INTEGER DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (owner_id) REFERENCES users(id)
);

-- Playlist membership table (many-to-many)
CREATE TABLE IF NOT EXISTS playlist_items (
    playlist_id TEXT NOT NULL,
    media_id TEXT NOT NULL,
    position INTEGER NOT NULL,
    PRIMARY KEY (playlist_id, media_id),
    FOREIGN KEY (playlist_id) REFERENCES playlists(id) ON DELETE CASCADE,
    FOREIGN KEY (media_id) REFERENCES media_items(id) ON DELETE CASCADE
);

-- Playback queue table
CREATE TABLE IF NOT EXISTS playback_queue (
    id TEXT PRIMARY KEY,
    media_id TEXT NOT NULL,
    position INTEGER NOT NULL,
    added_by TEXT,
    added_at TEXT NOT NULL,
    FOREIGN KEY (media_id) REFERENCES media_items(id),
    FOREIGN KEY (added_by) REFERENCES users(id)
);

-- Playback state key-value store
CREATE TABLE IF NOT EXISTS playback_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Indices for common queries
CREATE INDEX IF NOT EXISTS idx_media_items_format ON media_items(format);
CREATE INDEX IF NOT EXISTS idx_media_items_album ON media_items(album);
CREATE INDEX IF NOT EXISTS idx_media_items_artist ON media_items(artist);
CREATE INDEX IF NOT EXISTS idx_media_items_title ON media_items(title);
CREATE INDEX IF NOT EXISTS idx_playlists_owner ON playlists(owner_id);
"#;

/// Database connection wrapper
#[derive(Clone)]
pub struct MediaDatabase {
    conn: Arc<Connection>,
}

impl MediaDatabase {
    /// Open or create the database at the given path
    pub fn new(path: &str) -> SqlResult<Self> {
        info!(db_path = path, "Opening database");
        let conn = Connection::open(path)?;
        Self::initialize(&conn)?;
        Ok(Self { conn: Arc::new(conn) })
    }

    /// Open an in-memory database (useful for tests)
    pub fn new_in_memory() -> SqlResult<Self> {
        info!("Opening in-memory database");
        let conn = Connection::open_in_memory()?;
        Self::initialize(&conn)?;
        Ok(Self { conn: Arc::new(conn) })
    }

    /// Run schema migrations
    fn initialize(conn: &Connection) -> SqlResult<()> {
        for statement in SCHEMA_SQL.split(';') {
            let statement = statement.trim();
            if !statement.is_empty() {
                debug!("Executing: {}", statement.chars().take(60).collect::<String>());
                conn.execute(statement, ())?;
            }
        }
        info!("Database schema initialized");
        Ok(())
    }

    /// Get the underlying connection (for advanced queries)
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    // ----------------------------------------------------------------
    // User CRUD
    // ----------------------------------------------------------------

    /// Insert a new user
    pub fn insert_user(&self, user: &User) -> SqlResult<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO users (id, username, email, password_hash, totp_secret, \
             totp_verified, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                user.id.to_string(),
                &user.username,
                user.email.as_deref(),
                &user.password_hash,
                user.totp_secret.as_deref(),
                if user.totp_verified { 1 } else { 0 },
                user.created_at.to_rfc3339(),
                user.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    /// Find a user by username
    pub fn find_user_by_username(&self, username: &str) -> SqlResult<Option<User>> {
        let row = self.conn.query_row(
            "SELECT id, username, email, password_hash, totp_secret, totp_verified, \
             created_at, updated_at FROM users WHERE username = ?1",
            [username],
            |row| Self::row_to_user(row),
        );
        match row {
            Ok(user) => Ok(Some(user)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Find a user by ID
    pub fn find_user_by_id(&self, id: &str) -> SqlResult<Option<User>> {
        let row = self.conn.query_row(
            "SELECT id, username, email, password_hash, totp_secret, totp_verified, \
             created_at, updated_at FROM users WHERE id = ?1",
            [id],
            |row| Self::row_to_user(row),
        );
        match row {
            Ok(user) => Ok(Some(user)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Update user's TOTP secret
    pub fn update_totp_secret(&self, user_id: &str, secret: &str) -> SqlResult<()> {
        self.conn.execute(
            "UPDATE users SET totp_secret = ?1, updated_at = ?2 WHERE id = ?3",
            params![secret, chrono::Utc::now().to_rfc3339(), user_id],
        )?;
        Ok(())
    }

    /// Mark TOTP as verified for a user
    pub fn verify_totp(&self, user_id: &str) -> SqlResult<()> {
        self.conn.execute(
            "UPDATE users SET totp_verified = 1, updated_at = ?1 WHERE id = ?2",
            params![chrono::Utc::now().to_rfc3339(), user_id],
        )?;
        Ok(())
    }

    // ----------------------------------------------------------------
    // Media CRUD
    // ----------------------------------------------------------------

    /// Insert or update a media item (upsert by file_path)
    pub fn upsert_media_item(&self, item: &MediaItem) -> SqlResult<()> {
        self.conn.execute(
            r#"INSERT INTO media_items (id, title, file_path, file_size, duration_secs, format,
                              bitrate, sample_rate, channels, album, artist, genre,
                              track_number, year, artwork_path, added_at, modified_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
               ON CONFLICT(file_path) DO UPDATE SET
                   title = excluded.title,
                   format = excluded.format,
                   album = excluded.album,
                   artist = excluded.artist,
                   modified_at = excluded.modified_at"#,
            params![
                item.id.to_string(),
                &item.title,
                &item.file_path,
                item.file_size,
                item.duration_secs,
                &item.format,
                item.bitrate,
                item.sample_rate,
                item.channels,
                item.album.as_deref(),
                item.artist.as_deref(),
                item.genre.as_deref(),
                item.track_number,
                item.year,
                item.artwork_path.as_deref(),
                item.added_at.to_rfc3339(),
                item.modified_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    /// Find a media item by ID
    pub fn find_media_item(&self, id: &str) -> SqlResult<Option<MediaItem>> {
        let row = self.conn.query_row(
            "SELECT id, title, file_path, file_size, duration_secs, format, bitrate, \
             sample_rate, channels, album, artist, genre, track_number, year, \
             artwork_path, added_at, modified_at FROM media_items WHERE id = ?1",
            [id],
            |row| Self::row_to_media_item(row),
        );
        match row {
            Ok(item) => Ok(Some(item)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// List media items with pagination and optional format filter
    pub fn list_media_items(
        &self,
        limit: i64,
        offset: i64,
        format_filter: Option<&str>,
    ) -> SqlResult<Vec<MediaItem>> {
        let sql = match format_filter {
            Some(f) => format!(
                "SELECT id, title, file_path, file_size, duration_secs, format, bitrate, \
                 sample_rate, channels, album, artist, genre, track_number, year, \
                 artwork_path, added_at, modified_at FROM media_items WHERE format = ?1 ORDER BY title LIMIT ?2 OFFSET ?3"
            ),
            None => format!(
                "SELECT id, title, file_path, file_size, duration_secs, format, bitrate, \
                 sample_rate, channels, album, artist, genre, track_number, year, \
                 artwork_path, added_at, modified_at FROM media_items ORDER BY title LIMIT ?1 OFFSET ?2"
            ),
        };

        let items: SqlResult<Vec<MediaItem>> = if format_filter.is_some() {
            self.conn.prepare(&sql)?.query_map(
                params![format_filter.unwrap(), limit, offset],
                |row| Self::row_to_media_item(row),
            )?.collect()
        } else {
            self.conn.prepare(&sql)?.query_map(
                params![limit, offset],
                |row| Self::row_to_media_item(row),
            )?.collect()
        };
        items
    }

    /// Search media items by title (LIKE, case-insensitive)
    pub fn search_media_items(&self, query: &str, limit: i64) -> SqlResult<Vec<MediaItem>> {
        let pattern = format!("%{}%", query);
        let rows = self.conn.prepare(
            "SELECT id, title, file_path, file_size, duration_secs, format, bitrate, \
             sample_rate, channels, album, artist, genre, track_number, year, \
             artwork_path, added_at, modified_at FROM media_items \
             WHERE title LIKE ?1 OR album LIKE ?1 OR artist LIKE ?1 \
             ORDER BY title LIMIT ?2"
        )?.query_map(params![pattern, limit], |row| Self::row_to_media_item(row))?;

        rows.collect()
    }

    /// Find a media item by file path
    pub fn find_media_item_by_path(&self, file_path: &str) -> SqlResult<Option<MediaItem>> {
        let row = self.conn.query_row(
            "SELECT id, title, file_path, file_size, duration_secs, format, bitrate, \
             sample_rate, channels, album, artist, genre, track_number, year, \
             artwork_path, added_at, modified_at FROM media_items WHERE file_path = ?1",
            [file_path],
            |row| Self::row_to_media_item(row),
        );
        match row {
            Ok(item) => Ok(Some(item)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Upsert a media item with an explicit ID (for scanner use)
    pub fn upsert_media_item_with_id(
        &self,
        id: &str,
        title: &str,
        file_path: &str,
        file_size: u64,
        duration_secs: Option<i64>,
        format: &str,
        bitrate: Option<i32>,
        sample_rate: Option<i32>,
        channels: Option<i32>,
        album: &Option<String>,
        artist: &Option<String>,
        genre: &Option<String>,
        track_number: Option<i32>,
        year: Option<i32>,
        artwork_path: &Option<String>,
        added_at: chrono::DateTime<chrono::Utc>,
        modified_at: chrono::DateTime<chrono::Utc>,
    ) -> SqlResult<()> {
        self.conn.execute(
            r#"INSERT INTO media_items (id, title, file_path, file_size, duration_secs, format,
                              bitrate, sample_rate, channels, album, artist, genre,
                              track_number, year, artwork_path, added_at, modified_at)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
               ON CONFLICT(id) DO UPDATE SET
                   title = excluded.title,
                   file_size = excluded.file_size,
                   duration_secs = excluded.duration_secs,
                   format = excluded.format,
                   bitrate = excluded.bitrate,
                   sample_rate = excluded.sample_rate,
                   channels = excluded.channels,
                   album = excluded.album,
                   artist = excluded.artist,
                   genre = excluded.genre,
                   track_number = excluded.track_number,
                   year = excluded.year,
                   artwork_path = excluded.artwork_path,
                   modified_at = excluded.modified_at"#,
            params![
                id,
                title,
                file_path,
                file_size,
                duration_secs,
                format,
                bitrate,
                sample_rate,
                channels,
                album,
                artist,
                genre,
                track_number,
                year,
                artwork_path,
                added_at.to_rfc3339(),
                modified_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    /// Convenience wrapper: insert or update a media item with an explicit ID.
    /// Delegates to `upsert_media_item_with_id`.
    pub fn insert_media_item(
        &self,
        id: &str,
        title: &str,
        file_path: &str,
        file_size: u64,
        duration_secs: Option<i64>,
        format: &str,
        bitrate: Option<i32>,
        sample_rate: Option<i32>,
        channels: Option<i32>,
        album: &Option<String>,
        artist: &Option<String>,
        genre: &Option<String>,
        track_number: Option<i32>,
        year: Option<i32>,
        artwork_path: &Option<String>,
        added_at: chrono::DateTime<chrono::Utc>,
        modified_at: chrono::DateTime<chrono::Utc>,
    ) -> SqlResult<()> {
        self.upsert_media_item_with_id(
            id, title, file_path, file_size, duration_secs, format,
            bitrate, sample_rate, channels, album, artist, genre,
            track_number, year, artwork_path, added_at, modified_at,
        )
    }

    /// Get all media item file paths from the database (for incremental update)
    pub fn get_all_media_item_paths(&self) -> SqlResult<Vec<(String, String)>> {
        let rows = self.conn.prepare(
            "SELECT id, file_path FROM media_items"
        )?.query_map([], |row| {
            let id: String = row.get(0)?;
            let file_path: String = row.get(1)?;
            Ok((id, file_path))
        })?;
        rows.collect()
    }

    /// Delete a media item by file path (for incremental update)
    pub fn delete_media_item_by_path(&self, file_path: &str) -> SqlResult<()> {
        self.conn.execute(
            "DELETE FROM media_items WHERE file_path = ?1",
            params![file_path],
        )?;
        Ok(())
    }

    /// Count media items, optionally filtered by format
    pub fn count_media_items(&self, format_filter: Option<&str>) -> SqlResult<i64> {
        let sql = match format_filter {
            Some(f) => format!(
                "SELECT COUNT(*) FROM media_items WHERE format = ?1"
            ),
            None => "SELECT COUNT(*) FROM media_items".to_string(),
        };

        self.conn.query_row(
            &sql,
            params![format_filter],
            |row| row.get(0),
        )
    }

    // ----------------------------------------------------------------
    // Playlist CRUD
    // ----------------------------------------------------------------

    /// Insert a new playlist
    pub fn insert_playlist(&self, playlist: &Playlist) -> SqlResult<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO playlists (id, name, description, owner_id, item_count, \
             created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                playlist.id.to_string(),
                &playlist.name,
                playlist.description.as_deref(),
                playlist.owner_id.to_string(),
                playlist.item_count,
                playlist.created_at.to_rfc3339(),
                playlist.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    /// Add a media item to a playlist
    pub fn add_to_playlist(&self, playlist_id: &str, media_id: &str, position: i32) -> SqlResult<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO playlist_items (playlist_id, media_id, position) VALUES (?1, ?2, ?3)",
            params![playlist_id, media_id, position],
        )?;

        // Update item count
        self.conn.execute(
            "UPDATE playlists SET item_count = (SELECT COUNT(*) FROM playlist_items WHERE playlist_id = ?1) \
             WHERE id = ?1",
            params![playlist_id],
        )?;
        Ok(())
    }

    /// Get all media items in a playlist ordered by position
    pub fn get_playlist_items(&self, playlist_id: &str) -> SqlResult<Vec<MediaItem>> {
        let rows = self.conn.prepare(
            r#"SELECT m.id, m.title, m.file_path, m.file_size, m.duration_secs, m.format, m.bitrate,
                      m.sample_rate, m.channels, m.album, m.artist, m.genre, m.track_number, m.year,
                      m.artwork_path, m.added_at, m.modified_at
               FROM media_items m
               JOIN playlist_items pi ON m.id = pi.media_id
               WHERE pi.playlist_id = ?1
               ORDER BY pi.position"#
        )?.query_map(params![playlist_id], |row| Self::row_to_media_item(row))?;

        rows.collect()
    }

    // ----------------------------------------------------------------
    // Queue CRUD
    // ----------------------------------------------------------------

    /// Insert a new queue item
    pub fn insert_queue_item(&self, item: &QueueItem) -> SqlResult<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO playback_queue (id, media_id, position, added_by, added_at) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                item.id.to_string(),
                item.media_id.to_string(),
                item.position,
                item.added_by.map(|u| u.to_string()),
                item.added_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    /// Get all queue items ordered by position
    pub fn get_queue_items(&self) -> SqlResult<Vec<QueueItem>> {
        let rows = self.conn.prepare(
            "SELECT id, media_id, position, added_by, added_at FROM playback_queue ORDER BY position"
        )?.query_map([], |row| Self::row_to_queue_item(row))?;

        rows.collect()
    }

    /// Clear the playback queue
    pub fn clear_queue(&self) -> SqlResult<()> {
        self.conn.execute("DELETE FROM playback_queue", [])?;
        Ok(())
    }

    // ----------------------------------------------------------------
    // Playback State CRUD
    // ----------------------------------------------------------------

    /// Save a playback state entry (upsert by key)
    pub fn save_playback_state(&self, key: &str, value: &str) -> SqlResult<()> {
        self.conn.execute(
            "INSERT INTO playback_state (key, value, updated_at) VALUES (?1, ?2, ?3) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, chrono::Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    /// Get a playback state entry by key
    pub fn get_playback_state(&self, key: &str) -> SqlResult<Option<String>> {
        let row = self.conn.query_row(
            "SELECT value FROM playback_state WHERE key = ?1",
            [key],
            |row| row.get::<_, String>(0),
        );
        match row {
            Ok(value) => Ok(Some(value)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

// ---------------------------------------------------------------------------
// Row parsers
// ---------------------------------------------------------------------------

/// Helper: parse a row column as a Uuid, converting to rusqlite::Error on failure.
fn parse_uuid_col(row: &rusqlite::Row, idx: usize) -> SqlResult<Uuid> {
    let s: String = row.get(idx)?;
    Uuid::parse_str(&s).map_err(|_| rusqlite::Error::QueryReturnedNoRows)
}

/// Helper: parse a row column as an RFC-3339 DateTime,
/// converting to rusqlite::Error on failure.
fn parse_datetime_col(row: &rusqlite::Row, idx: usize) -> SqlResult<DateTime<chrono::FixedOffset>> {
    let s: String = row.get(idx)?;
    DateTime::parse_from_rfc3339(&s)
        .map_err(|_| rusqlite::Error::QueryReturnedNoRows)
}

impl MediaDatabase {
    fn row_to_user(row: &rusqlite::Row) -> SqlResult<User> {
        Ok(User {
            id: parse_uuid_col(row, 0)?,
            username: row.get(1)?,
            email: row.get(2)?,
            password_hash: row.get(3)?,
            totp_secret: row.get(4)?,
            totp_verified: row.get::<_, i64>(5)? == 1,
            created_at: parse_datetime_col(row, 6)?.into(),
            updated_at: parse_datetime_col(row, 7)?.into(),
        })
    }

    fn row_to_media_item(row: &rusqlite::Row) -> SqlResult<MediaItem> {
        Ok(MediaItem {
            id: parse_uuid_col(row, 0)?,
            title: row.get(1)?,
            file_path: row.get(2)?,
            file_size: row.get(3)?,
            duration_secs: row.get(4)?,
            format: row.get(5)?,
            bitrate: row.get(6)?,
            sample_rate: row.get(7)?,
            channels: row.get(8)?,
            album: row.get(9)?,
            artist: row.get(10)?,
            genre: row.get(11)?,
            track_number: row.get(12)?,
            year: row.get(13)?,
            artwork_path: row.get(14)?,
            added_at: parse_datetime_col(row, 15)?.into(),
            modified_at: parse_datetime_col(row, 16)?.into(),
        })
    }

    fn row_to_queue_item(row: &rusqlite::Row) -> SqlResult<QueueItem> {
        let media_id: String = row.get(1)?;
        Ok(QueueItem {
            id: parse_uuid_col(row, 0)?,
            media_id: Uuid::parse_str(&media_id).map_err(|_| rusqlite::Error::QueryReturnedNoRows)?,
            position: row.get(2)?,
            added_by: row.get::<_, Option<String>>(3)?.and_then(|s| Uuid::parse_str(&s).ok()),
            added_at: parse_datetime_col(row, 4)?.into(),
        })
    }
}
