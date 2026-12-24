use rusqlite::Connection;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

pub fn open_or_init(app: &AppHandle) -> Result<Connection, Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    let conn = Connection::open(dir.join("library.db"))?;

    // Performance pragmas (v0.6.0)
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "cache_size", -10_000)?;      // 10 MB page cache
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;

    migrate(&conn)?;
    Ok(conn)
}

fn migrate(conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let mut v: i32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if v < 1 {
        conn.execute_batch(include_str!("../../migrations/001_initial.sql"))?;
        v = 1;
    }
    if v < 2 {
        conn.execute_batch(include_str!("../../migrations/002_library.sql"))?;
        v = 2;
    }
    if v < 3 {
        conn.execute_batch(include_str!("../../migrations/003_lyrics.sql"))?;
        v = 3;
    }
    if v < 4 {
        conn.execute_batch(include_str!("../../migrations/004_downloads.sql"))?;
        v = 4;
    }
    if v < 5 {
        conn.execute_batch(include_str!("../../migrations/005_artwork.sql"))?;
        v = 5;
    }
    conn.pragma_update(None, "user_version", v)?;
    Ok(())
}

pub fn data_dir(app: &AppHandle) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}