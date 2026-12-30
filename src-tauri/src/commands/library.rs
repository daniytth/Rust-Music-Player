use crate::commands::TrackRow;
use crate::library::duplicates::{self, DuplicateGroup};
use crate::metadata::{self, EditMeta};
use crate::AppState;
use std::path::Path;
use tauri::{AppHandle, Manager, State};

// ---- Duplicates ----

#[tauri::command]
pub fn find_duplicates(state: State<'_, AppState>) -> Result<Vec<DuplicateGroup>, String> {
    let conn = state.db.lock();
    duplicates::find_metadata_duplicates(&conn)
}

#[tauri::command]
pub fn delete_duplicate(
    track_id: String,
    delete_file: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let (path, artwork_path): (String, Option<String>) = {
        let conn = state.db.lock();
        let row = conn
            .query_row(
                "SELECT path, artwork_path FROM tracks WHERE id = ?1",
                [&track_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .map_err(|e| format!("track not found: {}", e))?;
        conn.execute("DELETE FROM tracks WHERE id = ?1", [&track_id])
            .map_err(|e| e.to_string())?;
        // Also delete from playlist_tracks/favorites/history (cascade deletes handle these,
        // but let's be explicit for safety)
        conn.execute("DELETE FROM playlist_tracks WHERE track_id = ?1", [&track_id])
            .ok();
        conn.execute("DELETE FROM favorites WHERE track_id = ?1", [&track_id])
            .ok();
        row
    };

    // Optionally delete the underlying file
    if delete_file {
        let _ = std::fs::remove_file(&path);
    }
    if let Some(art) = artwork_path {
        let _ = std::fs::remove_file(art);
    }
    Ok(())
}

// ---- Metadata editing ----

#[tauri::command]
pub fn edit_track_metadata(
    track_id: String,
    edit: EditMeta,
    state: State<'_, AppState>,
) -> Result<TrackRow, String> {
    // Read the track path
    let path: String = {
        let conn = state.db.lock();
        conn.query_row("SELECT path FROM tracks WHERE id = ?1", [&track_id], |r| r.get(0))
            .map_err(|e| format!("track not found: {}", e))?
    };

    // Write metadata to the file (this may fail — read-only, unsupported format)
    metadata::write_metadata(Path::new(&path), &edit)?;

    // Re-read from the file and update the DB. This ensures DB and file are in sync —
    // if lofty round-tripped the tags differently (e.g. dropped empty fields),
    // we reflect what's actually on disk.
    let meta = metadata::read(Path::new(&path))
        .ok_or_else(|| "failed to re-read metadata after save".to_string())?;

    let conn = state.db.lock();
    conn.execute(
        "UPDATE tracks SET
            title = ?2, artist = ?3, album = ?4, album_artist = ?5,
            year = ?6, genre = ?7, updated_at = unixepoch()
         WHERE id = ?1",
        rusqlite::params![
            track_id,
            meta.title,
            meta.artist,
            meta.album,
            meta.album_artist,
            meta.year,
            meta.genre,
        ],
    )
    .map_err(|e| e.to_string())?;

    // Return the updated row
    let row = conn
        .query_row(
            "SELECT id, path, title, artist, album, duration_ms FROM tracks WHERE id = ?1",
            [&track_id],
            |r| {
                Ok(TrackRow {
                    id: r.get(0)?,
                    path: r.get(1)?,
                    title: r.get(2)?,
                    artist: r.get(3)?,
                    album: r.get(4)?,
                    duration_ms: r.get(5)?,
                })
            },
        )
        .map_err(|e| e.to_string())?;

    Ok(row)
}

// ---- Artwork editing ----

#[tauri::command]
pub fn edit_track_artwork(
    track_id: String,
    image_path: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let track_path: String = {
        let conn = state.db.lock();
        conn.query_row("SELECT path FROM tracks WHERE id = ?1", [&track_id], |r| r.get(0))
            .map_err(|e| format!("track not found: {}", e))?
    };

    // Read the new image bytes
    let bytes = std::fs::read(&image_path)
        .map_err(|e| format!("read image: {}", e))?;

    if bytes.is_empty() {
        return Err("image file is empty".to_string());
    }

    // Write artwork into the file's tags
    metadata::write_artwork(Path::new(&track_path), &bytes)?;

    // Invalidate the cached artwork file so the next ensure_track_artwork call
    // re-extracts from the updated file.
    let old_artwork: Option<String> = {
        let conn = state.db.lock();
        let old = conn
            .query_row("SELECT artwork_path FROM tracks WHERE id = ?1", [&track_id], |r| r.get(0))
            .ok()
            .flatten();
        conn.execute("UPDATE tracks SET artwork_path = NULL WHERE id = ?1", [&track_id])
            .map_err(|e| e.to_string())?;
        old
    };

    if let Some(p) = old_artwork {
        let _ = std::fs::remove_file(p);
    }

    // Re-extract from the updated file
    let bytes = metadata::extract_artwork(Path::new(&track_path))
        .ok_or_else(|| "failed to re-extract artwork after save".to_string())?;

    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("artwork");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let out = dir.join(&track_id);
    std::fs::write(&out, &bytes).map_err(|e| e.to_string())?;
    let out_str = out.to_string_lossy().into_owned();

    let conn = state.db.lock();
    conn.execute(
        "UPDATE tracks SET artwork_path = ?1 WHERE id = ?2",
        rusqlite::params![out_str, track_id],
    )
    .map_err(|e| e.to_string())?;

    Ok(Some(out_str))
}

// ---- Folder watcher ----

#[tauri::command]
pub fn watcher_start(
    folder: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .watcher
        .start(Path::new(&folder), app, state.db.clone())?;

    let conn = state.db.lock();
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('watch_enabled', 'true')
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn watcher_stop(state: State<'_, AppState>) -> Result<(), String> {
    state.watcher.stop();
    let conn = state.db.lock();
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('watch_enabled', 'false')
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn watcher_status(state: State<'_, AppState>) -> Result<Option<String>, String> {
    Ok(state
        .watcher
        .watched_folder()
        .map(|p| p.to_string_lossy().into_owned()))
}