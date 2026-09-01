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
}
