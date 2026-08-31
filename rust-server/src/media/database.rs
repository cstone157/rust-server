//! SQLite database layer for media metadata caching.
//!
//! Handles CRUD operations for media items and playlists using SQLite.

use rusqlite::{Connection, Result};

/// Initialize the SQLite database schema if it doesn't exist.
pub fn init_db(db_path: &std::path::Path) -> Result<Connection> {
    let conn = Connection::open(db_path)?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS media_items (
            id TEXT PRIMARY KEY,
            path TEXT NOT NULL UNIQUE,
            title TEXT,
            artist TEXT,
            album TEXT,
            duration_secs INTEGER,
            genre TEXT,
            added_at TEXT NOT NULL
        )",
        (),
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS playlists (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            item_ids TEXT NOT NULL
        )",
        (),
    )?;

    Ok(conn)
}
