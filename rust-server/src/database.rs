//! SQLite database layer for users and media metadata caching.
//!
//! Provides schema initialization, connection management, and common
//! database operations for both authentication (users) and the
//! media library.

use rusqlite::{Connection, Result};
use std::path::Path;

/// Application-wide database connection manager.
pub struct Database {
    conn: Connection,
}

impl Database {
    /// Open or create the SQLite database at the given path and initialize schema.
    pub fn new(db_path: &Path) -> Result<Self> {
        // Ensure parent directory exists
        if let Some(parent) = db_path.parent() {
            if !parent.exists() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    eprintln!("Failed to create database dir {:?}: {}", parent, e);
                    rusqlite::Error::ExecuteReturnedResults
                })?;
            }
        }

        let conn = Connection::open(db_path)?;
        Self::initialize(&conn)?;

        Ok(Self { conn })
    }

    /// Run initial schema setup on the database connection.
    fn initialize(conn: &Connection) -> Result<()> {
        // Enable WAL mode for better concurrency during scanning + serving
        conn.execute_batch("PRAGMA journal_mode=WAL;")?;

        // Enable foreign key enforcement
        conn.execute_batch("PRAGMA foreign_keys=ON;")?;

        // Track schema version for future migrations
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS _schema_version (
                version INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL DEFAULT (datetime('now'))
            );",
        )?;

        // Only run migrations if no version is set (first-time setup)
        let has_version: Result<i64, _> = conn.query_row(
            "SELECT COUNT(*) FROM _schema_version",
            [],
            |row| row.get(0),
        );

        match has_version {
            Ok(0) => {
                // Run all schema creation statements
                Self::create_tables(conn)?;
                // Record version
                conn.execute("INSERT INTO _schema_version (version) VALUES (1)", [])?;
            }
            Err(_) => {
                // Table doesn't exist yet, create everything
                Self::create_tables(conn)?;
                conn.execute("INSERT INTO _schema_version (version) VALUES (1)", [])?;
            }
            Ok(v) => {
                // If version < 1, run migrations (none yet but future-proofed)
                if v < 1 {
                    Self::create_tables(conn)?;
                    conn.execute("UPDATE _schema_version SET version = 1", [])?;
                }
            }
        }

        Ok(())
    }

    /// Create all application tables.
    fn create_tables(conn: &Connection) -> Result<()> {
        // ─── Users table (for 2FA authentication) ──────────────
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS users (
                id TEXT PRIMARY KEY,
                username TEXT UNIQUE NOT NULL,
                password_hash TEXT NOT NULL,
                totp_secret TEXT,
                totp_verified INTEGER DEFAULT 0,
                role TEXT NOT NULL DEFAULT 'user' CHECK(role IN ('admin', 'user')),
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT DEFAULT (datetime('now'))
            );

            CREATE INDEX IF NOT EXISTS idx_users_username ON users(username);",
        )?;

        // ─── Media items table (cached metadata) ────────────────
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS media_items (
                id TEXT PRIMARY KEY,
                path TEXT UNIQUE NOT NULL,
                title TEXT,
                artist TEXT,
                album TEXT,
                duration_secs INTEGER,
                bitrate INTEGER,
                sample_rate INTEGER,
                channels INTEGER,
                genre TEXT,
                year INTEGER,
                track_number INTEGER,
                file_size_bytes INTEGER,
                added_at TEXT NOT NULL DEFAULT (datetime('now')),
                last_scanned_at TEXT,
                format TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_media_path ON media_items(path);
            CREATE INDEX IF NOT EXISTS idx_media_title ON media_items(title);
            CREATE INDEX IF NOT EXISTS idx_media_artist ON media_items(artist);
            CREATE INDEX IF NOT EXISTS idx_media_album ON media_items(album);
            CREATE INDEX IF NOT EXISTS idx_media_genre ON media_items(genre);",
        )?;

        // ─── Playlists table (user-created collections) ─────────
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS playlists (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                created_by TEXT REFERENCES users(id),
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT DEFAULT (datetime('now'))
            );

            CREATE INDEX IF NOT EXISTS idx_playlist_name ON playlists(name);",
        )?;

        // ─── Playlist items (many-to-many mapping) ──────────────
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS playlist_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                media_item_id TEXT NOT NULL REFERENCES media_items(id) ON DELETE CASCADE,
                position INTEGER NOT NULL CHECK(position >= 0),
                UNIQUE(playlist_id, media_item_id),
                UNIQUE(playlist_id, position)
            );

            CREATE INDEX IF NOT EXISTS idx_playlist_item_plid ON playlist_items(playlist_id);
            CREATE INDEX IF NOT EXISTS idx_playlist_item_mid ON playlist_items(media_item_id);",
        )?;

        // ─── Playback history (optional analytics) ──────────────
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS playback_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                media_item_id TEXT NOT NULL REFERENCES media_items(id),
                played_at TEXT NOT NULL DEFAULT (datetime('now')),
                duration_played_secs INTEGER,
                stopped_by TEXT CHECK(stopped_by IN ('user', 'end', 'error'))
            );

            CREATE INDEX IF NOT EXISTS idx_history_mid ON playback_history(media_item_id);
            CREATE INDEX IF NOT EXISTS idx_history_played_at ON playback_history(played_at);",
        )?;

        Ok(())
    }

    /// Get a mutable reference to the connection for queries.
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    /// ─── Media Library Operations ──────────────────────────────

    /// Upsert a single media item into the cache. Uses INSERT OR REPLACE on the path unique key,
    /// so existing entries are updated and new ones are inserted — this is the core mechanism for
    /// incremental scanning (call once per discovered file).
    pub fn upsert_media_item(
        &self,
        id: &str,
        path: &str,
        title: Option<&str>,
        artist: Option<&str>,
        album: Option<&str>,
        duration_secs: Option<i64>,
        bitrate: Option<i32>,
        sample_rate: Option<i32>,
        channels: Option<i16>,
        genre: Option<&str>,
        year: Option<i32>,
        track_number: Option<u32>,
        file_size_bytes: Option<i64>,
        format: Option<&str>,
        last_scanned_at: &str,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO media_items (
                id, path, title, artist, album, duration_secs, bitrate, sample_rate, channels,
                genre, year, track_number, file_size_bytes, format, last_scanned_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            rusqlite::params![
                id, path, title, artist, album, duration_secs, bitrate, sample_rate, channels,
                genre, year, track_number, file_size_bytes, format, last_scanned_at,
            ],
        )?;
        Ok(())
    }

    /// Delete media items whose paths are not in the given list (for incremental scans — removes
    /// files that no longer exist on disk). Returns the count of deleted rows.
    pub fn delete_missing_media(&self, known_paths: &[String]) -> Result<usize> {
        if known_paths.is_empty() {
            return Ok(0);
        }

        let placeholders: String = (0..known_paths.len()).map(|_| "?").collect::<Vec<_>>().join(",");
        let sql = format!(
            "DELETE FROM media_items WHERE path NOT IN ({})",
            placeholders
        );

        let param_refs: Vec<&str> = known_paths.iter().map(|p| p.as_str()).collect();
        // Use rusqlite::params_from_iter to dynamically pass the parameter slice
        Ok(self.conn.execute(&sql, rusqlite::params_from_iter(param_refs.iter().copied()))?)
    }

    /// List all cached media items with optional pagination.
    pub fn list_media_items(
        &self,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<(String, String, Option<String>, Option<String>, Option<String>, Option<i64>)>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, title, artist, album, duration_secs FROM media_items ORDER BY title ASC LIMIT ? OFFSET ?",
        )?;
        let items = stmt.query_map(rusqlite::params![limit, offset], |row| {
            Ok((
                row.get("id")?,
                row.get("path")?,
                row.get::<_, Option<String>>("title")?,
                row.get::<_, Option<String>>("artist")?,
                row.get::<_, Option<String>>("album")?,
                row.get::<_, Option<i64>>("duration_secs")?,
            ))
        })?;
        items.collect()
    }

    /// Get total count of cached media items.
    pub fn media_item_count(&self) -> Result<usize> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM media_items",
            [],
            |row| row.get(0),
        )?;
        Ok(count as usize)
    }

    /// Search media items by keyword across title, artist, album, and genre (case-insensitive).
    pub fn search_media_items(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<(String, String, Option<String>, Option<String>, Option<String>)>> {
        let pattern = format!("%{}%", query);
        let mut stmt = self.conn.prepare(
            "SELECT id, path, title, artist, album FROM media_items
             WHERE title LIKE ? OR artist LIKE ? OR album LIKE ? OR genre LIKE ?
             ORDER BY title ASC LIMIT ?",
        )?;
        let items = stmt.query_map(rusqlite::params![&pattern, &pattern, &pattern, &pattern, limit], |row| {
            Ok((
                row.get("id")?,
                row.get("path")?,
                row.get::<_, Option<String>>("title")?,
                row.get::<_, Option<String>>("artist")?,
                row.get::<_, Option<String>>("album")?,
            ))
        })?;
        items.collect()
    }

    /// Get a single media item by its ID.
    pub fn get_media_item_by_id(
        &self,
        id: &str,
    ) -> Result<Option<(String, String, Option<String>, Option<String>, Option<String>, Option<i64>, Option<i32>, Option<i32>, Option<i16>, Option<String>, Option<i32>, Option<u32>, Option<i64>, Option<String>)>> {
        self.conn.query_row(
            "SELECT id, path, title, artist, album, duration_secs, bitrate, sample_rate, channels, genre, year, track_number, file_size_bytes, format FROM media_items WHERE id = ?",
            rusqlite::params![id],
            |row| {
                Ok(Some((
                    row.get("id")?,
                    row.get("path")?,
                    row.get::<_, Option<String>>("title")?,
                    row.get::<_, Option<String>>("artist")?,
                    row.get::<_, Option<String>>("album")?,
                    row.get::<_, Option<i64>>("duration_secs")?,
                    row.get::<_, Option<i32>>("bitrate")?,
                    row.get::<_, Option<i32>>("sample_rate")?,
                    row.get::<_, Option<i16>>("channels")?,
                    row.get::<_, Option<String>>("genre")?,
                    row.get::<_, Option<i32>>("year")?,
                    row.get::<_, Option<u32>>("track_number")?,
                    row.get::<_, Option<i64>>("file_size_bytes")?,
                    row.get::<_, Option<String>>("format")?,
                )))
            },
        )
    }

    /// Count media items grouped by album. Useful for library overview.
    pub fn get_album_counts(&self) -> Result<Vec<(Option<String>, i64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT album, COUNT(*) as cnt FROM media_items WHERE album IS NOT NULL GROUP BY album ORDER BY cnt DESC",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get("album")?, row.get("cnt")?)))?;
        rows.collect()
    }

    /// Count media items grouped by artist.
    pub fn get_artist_counts(&self) -> Result<Vec<(Option<String>, i64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT artist, COUNT(*) as cnt FROM media_items WHERE artist IS NOT NULL GROUP BY artist ORDER BY cnt DESC",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get("artist")?, row.get("cnt")?)))?;
        rows.collect()
    }
}
