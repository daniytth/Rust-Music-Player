use crate::audio::eq::{self as eq_mod, EqPreset, EqState};
use crate::audio::sleep_timer::{SleepTimerInfo, SleepTimerState};
use crate::audio::RgMode;
use crate::library::ScanReport;
use crate::metadata::{self, TrackMeta};
use crate::AppState;
use rusqlite::Connection;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

pub mod discord;
pub mod downloads;
pub mod library;
pub mod lyrics;
pub mod online;

#[derive(Serialize)]
pub struct TrackRow {
    pub id: String,
    pub path: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<i64>,
}

#[derive(Serialize)]
pub struct AlbumRow {
    pub album: String,
    pub album_artist: Option<String>,
    pub year: Option<i32>,
    pub track_count: i64,
}

#[derive(Serialize)]
pub struct ArtistRow {
    pub artist: String,
    pub track_count: i64,
}

#[derive(Serialize)]
pub struct PlaylistRow {
    pub id: String,
    pub name: String,
    pub track_count: i64,
}

#[derive(Serialize)]
pub struct HistoryRow {
    pub id: i64,
    pub played_at: i64,
    pub track: TrackRow,
}

fn track_by_path(conn: &Connection, path: &str) -> Option<TrackRow> {
    conn.query_row(
        "SELECT id,path,title,artist,album,duration_ms FROM tracks WHERE path = ?1",
        [path],
        |r| Ok(TrackRow {
            id: r.get(0)?,
            path: r.get(1)?,
            title: r.get(2)?,
            artist: r.get(3)?,
            album: r.get(4)?,
            duration_ms: r.get(5)?,
        }),
    )
    .ok()
}

// ---- Library ----

#[tauri::command]
pub fn import_files(paths: Vec<String>, state: State<'_, AppState>) -> Result<usize, String> {
    let conn = state.db.lock();
    let mut count = 0usize;
    for p in paths {
        let path = PathBuf::from(&p);
        let meta: Option<TrackMeta> = metadata::read(&path);
        let id = Uuid::new_v4().to_string();
        let r = conn.execute(
            "INSERT OR IGNORE INTO tracks
             (id, path, title, artist, album, album_artist, track_no, disc_no, year, genre, duration_ms)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            rusqlite::params![
                id,
                p,
                meta.as_ref().and_then(|m| m.title.clone()),
                meta.as_ref().and_then(|m| m.artist.clone()),
                meta.as_ref().and_then(|m| m.album.clone()),
                meta.as_ref().and_then(|m| m.album_artist.clone()),
                meta.as_ref().and_then(|m| m.track_no),
                meta.as_ref().and_then(|m| m.disc_no),
                meta.as_ref().and_then(|m| m.year),
                meta.as_ref().and_then(|m| m.genre.clone()),
                meta.as_ref().and_then(|m| m.duration_ms),
            ],
        );
        if r.is_ok() {
            count += 1;
        }
    }
    Ok(count)
}

#[tauri::command]
pub fn scan_folder(
    path: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ScanReport, String> {
    let conn = state.db.lock();
    let _ = conn.execute(
        "INSERT INTO settings(key,value) VALUES('music_folder',?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [&path],
    );
        Ok(crate::library::scan_folder(Path::new(&path), &conn, &app))
}

#[tauri::command]
pub fn get_music_folder(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let conn = state.db.lock();
    Ok(conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'music_folder'",
            [],
            |r| r.get(0),
        )
        .ok())
}

#[tauri::command]
pub fn list_tracks(state: State<'_, AppState>) -> Result<Vec<TrackRow>, String> {
    let conn = state.db.lock();
    let mut stmt = conn
        .prepare(
            "SELECT id,path,title,artist,album,duration_ms FROM tracks
             ORDER BY COALESCE(album,''), COALESCE(disc_no,0), COALESCE(track_no,0), COALESCE(title,'')",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<TrackRow> = stmt
        .query_map([], |r| {
            Ok(TrackRow {
                id: r.get(0)?,
                path: r.get(1)?,
                title: r.get(2)?,
                artist: r.get(3)?,
                album: r.get(4)?,
                duration_ms: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}

#[tauri::command]
pub fn search_tracks(query: String, state: State<'_, AppState>) -> Result<Vec<TrackRow>, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return list_tracks(state);
    }
    let conn = state.db.lock();
    let pattern = format!("%{}%", trimmed);
    let mut stmt = conn
        .prepare(
            "SELECT id,path,title,artist,album,duration_ms FROM tracks
             WHERE title   LIKE ?1 COLLATE NOCASE
                OR artist  LIKE ?1 COLLATE NOCASE
                OR album   LIKE ?1 COLLATE NOCASE
             ORDER BY COALESCE(album,''), COALESCE(disc_no,0), COALESCE(track_no,0), COALESCE(title,'')
             LIMIT 500",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<TrackRow> = stmt
        .query_map([pattern], |r| {
            Ok(TrackRow {
                id: r.get(0)?,
                path: r.get(1)?,
                title: r.get(2)?,
                artist: r.get(3)?,
                album: r.get(4)?,
                duration_ms: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}

#[tauri::command]
pub fn list_albums(state: State<'_, AppState>) -> Result<Vec<AlbumRow>, String> {
    let conn = state.db.lock();
    let mut stmt = conn
        .prepare(
            "SELECT COALESCE(album,''), COALESCE(album_artist, artist), MIN(year), COUNT(*)
             FROM tracks WHERE album IS NOT NULL
             GROUP BY album, COALESCE(album_artist, artist)
             ORDER BY COALESCE(album,'')",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<AlbumRow> = stmt
        .query_map([], |r| {
            Ok(AlbumRow {
                album: r.get(0)?,
                album_artist: r.get(1)?,
                year: r.get(2)?,
                track_count: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}

#[tauri::command]
pub fn list_album_tracks(
    album: String,
    album_artist: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<TrackRow>, String> {
    let conn = state.db.lock();
    let sql = if album_artist.is_some() {
        "SELECT id,path,title,artist,album,duration_ms FROM tracks
         WHERE album = ?1 AND COALESCE(album_artist, artist) = ?2
         ORDER BY COALESCE(disc_no,0), COALESCE(track_no,0), COALESCE(title,'')"
    } else {
        "SELECT id,path,title,artist,album,duration_ms FROM tracks
         WHERE album = ?1
         ORDER BY COALESCE(disc_no,0), COALESCE(track_no,0), COALESCE(title,'')"
    };
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let rows: Vec<TrackRow> = if let Some(aa) = album_artist {
        stmt.query_map(rusqlite::params![album, aa], |r| {
            Ok(TrackRow {
                id: r.get(0)?,
                path: r.get(1)?,
                title: r.get(2)?,
                artist: r.get(3)?,
                album: r.get(4)?,
                duration_ms: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect()
    } else {
        stmt.query_map(rusqlite::params![album], |r| {
            Ok(TrackRow {
                id: r.get(0)?,
                path: r.get(1)?,
                title: r.get(2)?,
                artist: r.get(3)?,
                album: r.get(4)?,
                duration_ms: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect()
    };
    Ok(rows)
}

#[tauri::command]
pub fn list_artists(state: State<'_, AppState>) -> Result<Vec<ArtistRow>, String> {
    let conn = state.db.lock();
    let mut stmt = conn
        .prepare(
            "SELECT artist, COUNT(*) FROM tracks
             WHERE artist IS NOT NULL AND artist <> ''
             GROUP BY artist ORDER BY artist",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<ArtistRow> = stmt
        .query_map([], |r| {
            Ok(ArtistRow {
                artist: r.get(0)?,
                track_count: r.get(1)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}

#[tauri::command]
pub fn list_artist_tracks(
    artist: String,
    state: State<'_, AppState>,
) -> Result<Vec<TrackRow>, String> {
    let conn = state.db.lock();
    let mut stmt = conn
        .prepare(
            "SELECT id,path,title,artist,album,duration_ms FROM tracks
             WHERE artist = ?1 ORDER BY COALESCE(album,''), COALESCE(track_no,0)",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<TrackRow> = stmt
        .query_map([artist], |r| {
            Ok(TrackRow {
                id: r.get(0)?,
                path: r.get(1)?,
                title: r.get(2)?,
                artist: r.get(3)?,
                album: r.get(4)?,
                duration_ms: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}

// ---- Playlists ----

#[tauri::command]
pub fn list_playlists(state: State<'_, AppState>) -> Result<Vec<PlaylistRow>, String> {
    let conn = state.db.lock();
    let mut stmt = conn
        .prepare(
            "SELECT p.id, p.name, (SELECT COUNT(*) FROM playlist_tracks WHERE playlist_id = p.id)
             FROM playlists p ORDER BY p.name",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<PlaylistRow> = stmt
        .query_map([], |r| {
            Ok(PlaylistRow {
                id: r.get(0)?,
                name: r.get(1)?,
                track_count: r.get(2)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}

#[tauri::command]
pub fn create_playlist(name: String, state: State<'_, AppState>) -> Result<PlaylistRow, String> {
    let conn = state.db.lock();
    let id = Uuid::new_v4().to_string();
    conn.execute("INSERT INTO playlists(id,name) VALUES (?1,?2)", [&id, &name])
        .map_err(|e| e.to_string())?;
    Ok(PlaylistRow {
        id,
        name,
        track_count: 0,
    })
}

#[tauri::command]
pub fn rename_playlist(id: String, name: String, state: State<'_, AppState>) -> Result<(), String> {
    let conn = state.db.lock();
    conn.execute(
        "UPDATE playlists SET name = ?2, updated_at = unixepoch() WHERE id = ?1",
        rusqlite::params![id, name],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn delete_playlist(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let conn = state.db.lock();
    conn.execute("DELETE FROM playlists WHERE id = ?1", [&id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn add_to_playlist(
    playlist_id: String,
    track_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let conn = state.db.lock();
    let next: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?1",
            [&playlist_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT OR IGNORE INTO playlist_tracks(playlist_id, track_id, position)
         VALUES (?1,?2,?3)",
        rusqlite::params![playlist_id, track_id, next],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn remove_from_playlist(
    playlist_id: String,
    track_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let conn = state.db.lock();
    conn.execute(
        "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2",
        rusqlite::params![playlist_id, track_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn list_playlist_tracks(
    playlist_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<TrackRow>, String> {
    let conn = state.db.lock();
    let mut stmt = conn
        .prepare(
            "SELECT t.id,t.path,t.title,t.artist,t.album,t.duration_ms
             FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
             WHERE pt.playlist_id = ?1 ORDER BY pt.position",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<TrackRow> = stmt
        .query_map([playlist_id], |r| {
            Ok(TrackRow {
                id: r.get(0)?,
                path: r.get(1)?,
                title: r.get(2)?,
                artist: r.get(3)?,
                album: r.get(4)?,
                duration_ms: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}

// ---- Favorites ----

#[tauri::command]
pub fn toggle_favorite(track_id: String, state: State<'_, AppState>) -> Result<bool, String> {
    let conn = state.db.lock();
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(1) FROM favorites WHERE track_id = ?1",
            [&track_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if exists > 0 {
        conn.execute("DELETE FROM favorites WHERE track_id = ?1", [&track_id])
            .map_err(|e| e.to_string())?;
        Ok(false)
    } else {
        conn.execute("INSERT INTO favorites(track_id) VALUES (?1)", [&track_id])
            .map_err(|e| e.to_string())?;
        Ok(true)
    }
}

#[tauri::command]
pub fn list_favorites(state: State<'_, AppState>) -> Result<Vec<TrackRow>, String> {
    let conn = state.db.lock();
    let mut stmt = conn
        .prepare(
            "SELECT t.id,t.path,t.title,t.artist,t.album,t.duration_ms
             FROM favorites f JOIN tracks t ON t.id = f.track_id
             ORDER BY f.added_at DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<TrackRow> = stmt
        .query_map([], |r| {
            Ok(TrackRow {
                id: r.get(0)?,
                path: r.get(1)?,
                title: r.get(2)?,
                artist: r.get(3)?,
                album: r.get(4)?,
                duration_ms: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}

#[tauri::command]
pub fn list_favorite_ids(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let conn = state.db.lock();
    let mut stmt = conn
        .prepare("SELECT track_id FROM favorites")
        .map_err(|e| e.to_string())?;
    let rows: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}

// ---- History ----

#[tauri::command]
pub fn list_history(limit: i64, state: State<'_, AppState>) -> Result<Vec<HistoryRow>, String> {
    let conn = state.db.lock();
    let mut stmt = conn
        .prepare(
            "SELECT h.id, h.played_at, t.id, t.path, t.title, t.artist, t.album, t.duration_ms
             FROM playback_history h JOIN tracks t ON t.id = h.track_id
             ORDER BY h.played_at DESC LIMIT ?1",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<HistoryRow> = stmt
        .query_map([limit], |r| {
            Ok(HistoryRow {
                id: r.get(0)?,
                played_at: r.get(1)?,
                track: TrackRow {
                    id: r.get(2)?,
                    path: r.get(3)?,
                    title: r.get(4)?,
                    artist: r.get(5)?,
                    album: r.get(6)?,
                    duration_ms: r.get(7)?,
                },
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>) -> Result<(), String> {
    let conn = state.db.lock();
    conn.execute("DELETE FROM playback_history", [])
        .map_err(|e| e.to_string())?;
    Ok(())
}

// ---- Artwork ----

#[tauri::command]
pub fn ensure_track_artwork(
    track_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let conn = state.db.lock();

    let existing: Option<String> = conn
        .query_row(
            "SELECT artwork_path FROM tracks WHERE id = ?1",
            [&track_id],
            |r| r.get(0),
        )
        .ok()
        .flatten();
    if let Some(p) = &existing {
        if std::path::Path::new(p).exists() {
            return Ok(existing);
        }
    }

    let track_path: String = conn
        .query_row(
            "SELECT path FROM tracks WHERE id = ?1",
            [&track_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("track not found: {}", e))?;

    let Some(bytes) = metadata::extract_artwork(Path::new(&track_path)) else {
        return Ok(None);
    };

    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("artwork");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let out = dir.join(&track_id);
    std::fs::write(&out, &bytes).map_err(|e| e.to_string())?;
    let out_str = out.to_string_lossy().into_owned();

    conn.execute(
        "UPDATE tracks SET artwork_path = ?1 WHERE id = ?2",
        rusqlite::params![out_str, track_id],
    )
    .map_err(|e| e.to_string())?;

    Ok(Some(out_str))
}

// ---- Player ----

#[tauri::command]
pub fn play_track(
    path: String,
    queue: Vec<String>,
    index: usize,
    state: State<'_, AppState>,
) -> Result<(), String> {
    // Look up the current track's duration.
    let current_duration_ms: Option<u64> = {
        let conn = state.db.lock();
        conn.query_row(
            "SELECT duration_ms FROM tracks WHERE path = ?1",
            [&path],
            |r| r.get::<_, Option<i64>>(0),
        )
        .ok()
        .flatten()
        .and_then(|ms| if ms > 0 { Some(ms as u64) } else { None })
    };

    // Look up the "next" track's duration — mirrors the engine's peek_next
    // logic. Under shuffle, the engine picks randomly later so we skip the
    // preload (crossfade degrades to gapless for those transitions).
    let next_duration_ms: Option<u64> = {
        let shuffle_on = state.audio.lock().shuffle();
        if shuffle_on {
            None
        } else if let Some(next_path) = queue.get(index + 1) {
            let conn = state.db.lock();
            conn.query_row(
                "SELECT duration_ms FROM tracks WHERE path = ?1",
                [next_path],
                |r| r.get::<_, Option<i64>>(0),
            )
            .ok()
            .flatten()
            .and_then(|ms| if ms > 0 { Some(ms as u64) } else { None })
        } else {
            None
        }
    };

    let mut engine = state.audio.lock();
    engine.set_queue(queue.into_iter().map(PathBuf::from).collect(), index);
    engine.set_current_duration_ms(current_duration_ms);
    engine.set_next_duration_ms(next_duration_ms);
    engine
        .play_path(&PathBuf::from(&path))
        .map_err(|e| e.to_string())?;
    drop(engine);

    let conn = state.db.lock();
        crate::library::record_play(&conn, Path::new(&path));
    Ok(())
}

#[tauri::command]
pub fn play_next(state: State<'_, AppState>) -> Result<Option<TrackRow>, String> {
    let mut engine = state.audio.lock();
    let Some(path) = engine.play_next() else {
        return Ok(None);
    };
    drop(engine);
    let conn = state.db.lock();
        crate::library::record_play(&conn, &path);
    Ok(track_by_path(&conn, &path.to_string_lossy()))
}

#[tauri::command]
pub fn play_previous(state: State<'_, AppState>) -> Result<Option<TrackRow>, String> {
    let mut engine = state.audio.lock();
    let Some(path) = engine.play_previous() else {
        return Ok(None);
    };
    drop(engine);
    let conn = state.db.lock();
        crate::library::record_play(&conn, &path);
    Ok(track_by_path(&conn, &path.to_string_lossy()))
}

#[tauri::command]
pub fn toggle_pause(state: State<'_, AppState>) -> Result<(), String> {
    state.audio.lock().toggle_pause();
    Ok(())
}

#[tauri::command]
pub fn stop(state: State<'_, AppState>) -> Result<(), String> {
    state.audio.lock().stop();
    Ok(())
}

#[tauri::command]
pub fn seek(position_ms: u64, state: State<'_, AppState>) -> Result<(), String> {
    let mut engine = state.audio.lock();
    engine
        .seek(Duration::from_millis(position_ms))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_volume(volume: f32, state: State<'_, AppState>) -> Result<(), String> {
    state.audio.lock().set_volume(volume);
    Ok(())
}

#[tauri::command]
pub fn set_shuffle(on: bool, state: State<'_, AppState>) -> Result<(), String> {
    state.audio.lock().set_shuffle(on);
    Ok(())
}

#[tauri::command]
pub fn set_repeat(mode: crate::audio::RepeatMode, state: State<'_, AppState>) -> Result<(), String> {
    state.audio.lock().set_repeat(mode);
    Ok(())
}

#[tauri::command]
pub fn get_position(state: State<'_, AppState>) -> Result<u64, String> {
    Ok(state.audio.lock().position().as_millis() as u64)
}

#[tauri::command]
pub fn clear_queue(state: State<'_, AppState>) -> Result<(), String> {
    let mut engine = state.audio.lock();
    engine.stop();
    engine.set_queue(Vec::new(), 0);
    Ok(())
}

#[tauri::command]
pub fn set_queue_only(
    queue: Vec<String>,
    index: usize,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let mut engine = state.audio.lock();
    engine.set_queue(queue.into_iter().map(PathBuf::from).collect(), index);
    Ok(())
}

#[tauri::command]
pub fn audio_cache_clear() -> Result<usize, String> {
    crate::audio::clear_transcode_cache()
}

// ---- Audio device commands ----

#[tauri::command]
pub fn list_audio_devices() -> Result<Vec<crate::audio::AudioDevice>, String> {
    Ok(crate::audio::list_output_devices())
}

#[tauri::command]
pub fn get_audio_device(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let conn = state.db.lock();
    Ok(conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'audio_device'",
            [],
            |r| r.get::<_, String>(0),
        )
        .ok()
        .filter(|s| !s.is_empty()))
}

#[tauri::command]
pub fn set_audio_device(
    device: Option<String>,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let actual = {
        let mut engine = state.audio.lock();
        engine.change_device(device).map_err(|e| e.to_string())?
    };

    let conn = state.db.lock();
    let value = actual.as_deref().unwrap_or("");
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('audio_device', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [value],
    )
    .map_err(|e| e.to_string())?;

    Ok(actual)
}

// ---- v1.5.0: Playback options ----

#[tauri::command]
pub fn get_playback_options(
    state: State<'_, AppState>,
) -> Result<crate::audio::PlaybackOptions, String> {
    let engine = state.audio.lock();
    Ok(engine.options())
}

#[tauri::command]
pub fn set_playback_speed(speed: f32, state: State<'_, AppState>) -> Result<f32, String> {
    let applied = {
        let mut engine = state.audio.lock();
        engine.set_speed(speed).map_err(|e| e.to_string())?;
        engine.speed()
    };
    let conn = state.db.lock();
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('playback_speed', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [applied.to_string()],
    )
    .map_err(|e| e.to_string())?;
    Ok(applied)
}

#[tauri::command]
pub fn set_replaygain_mode(mode: String, state: State<'_, AppState>) -> Result<(), String> {
    let rg_mode = RgMode::from_str(&mode);
    {
        let mut engine = state.audio.lock();
        engine.set_replaygain_mode(rg_mode).map_err(|e| e.to_string())?;
    }
    let conn = state.db.lock();
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('replaygain_mode', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [rg_mode.as_str()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn set_crossfade_secs(secs: f32, state: State<'_, AppState>) -> Result<(), String> {
    let mut engine = state.audio.lock();
    engine.set_crossfade_secs(secs);
    drop(engine);

    let conn = state.db.lock();
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('crossfade_secs', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [secs.to_string()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn set_fade_skip_on_transcode(on: bool, state: State<'_, AppState>) -> Result<(), String> {
    let mut engine = state.audio.lock();
    engine.set_fade_skip_on_transcode(on);
    drop(engine);

    let conn = state.db.lock();
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('fade_skip_on_transcode', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [on.to_string()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

// ---- v1.5.0: Sleep timer ----

#[tauri::command]
pub fn sleep_timer_get(state: State<'_, AppState>) -> Result<Option<SleepTimerInfo>, String> {
    let st = state.sleep_timer.lock();
    Ok(st.as_ref().map(|s| s.info()))
}

#[tauri::command]
pub fn sleep_timer_set(
    kind: String,
    minutes: Option<u64>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let new_state = match kind.as_str() {
        "end-of-track" => SleepTimerState::end_of_track(),
        "minutes" => {
            let mins = minutes.ok_or("minutes required for 'minutes' kind")?;
            if mins == 0 || mins > 24 * 60 {
                return Err("minutes must be between 1 and 1440".to_string());
            }
            SleepTimerState::minutes(mins)
        }
        _ => return Err(format!("unknown sleep timer kind '{}'", kind)),
    };
    *state.sleep_timer.lock() = Some(new_state);
    Ok(())
}

#[tauri::command]
pub fn sleep_timer_cancel(state: State<'_, AppState>) -> Result<(), String> {
    *state.sleep_timer.lock() = None;
    Ok(())
}

// ---- v1.6.0: Equalizer ----

#[tauri::command]
pub fn eq_presets() -> Vec<EqPreset> {
    eq_mod::presets()
}

#[tauri::command]
pub fn get_eq(state: State<'_, AppState>) -> Result<EqState, String> {
    let conn = state.db.lock();
    let get = |key: &str| -> Option<String> {
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [key],
            |r| r.get(0),
        )
        .ok()
    };
    let enabled = get("eq_enabled").map(|v| v == "true").unwrap_or(false);
    let preset = get("eq_preset").unwrap_or_else(|| "flat".to_string());
    let custom_gains: [f32; eq_mod::NUM_BANDS] = get("eq_custom_gains")
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or([0.0; eq_mod::NUM_BANDS]);

    let gains = if preset == "custom" {
        custom_gains
    } else {
        eq_mod::preset_gains(&preset).unwrap_or([0.0; eq_mod::NUM_BANDS])
    };

    Ok(EqState {
        enabled,
        preset,
        gains,
    })
}

#[tauri::command]
pub fn set_eq(eq: EqState, state: State<'_, AppState>) -> Result<(), String> {
    {
        let conn = state.db.lock();
        let set = |key: &str, value: &str| -> Result<(), String> {
            conn.execute(
                "INSERT INTO settings(key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                rusqlite::params![key, value],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        };
        set("eq_enabled", &eq.enabled.to_string())?;
        set("eq_preset", &eq.preset)?;
        if eq.preset == "custom" {
            let json = serde_json::to_string(&eq.gains).map_err(|e| e.to_string())?;
            set("eq_custom_gains", &json)?;
        }
    }

    let effective = if eq.enabled { Some(eq.gains) } else { None };
    let mut engine = state.audio.lock();
    engine.set_eq(effective).map_err(|e| e.to_string())?;
    Ok(())
}

// ---- v1.6.0: Visualizer ----

#[tauri::command]
pub async fn visualizer_spectrum(
    visualizer: State<'_, crate::audio::VisualizerTap>,
) -> Result<Vec<f32>, String> {
    Ok(visualizer.spectrum())
}

#[tauri::command]
pub async fn visualizer_waveform(
    visualizer: State<'_, crate::audio::VisualizerTap>,
) -> Result<Vec<f32>, String> {
    Ok(visualizer.waveform())
}

#[tauri::command]
pub fn visualizer_set_enabled(
    enabled: bool,
    visualizer: State<'_, crate::audio::VisualizerTap>,
) -> Result<(), String> {
    visualizer.set_enabled(enabled);
    Ok(())
}

#[tauri::command]
pub fn visualizer_get_style(state: State<'_, AppState>) -> Result<String, String> {
    let conn = state.db.lock();
    Ok(conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'visualizer_style'",
            [],
            |r| r.get::<_, String>(0),
        )
        .ok()
        .unwrap_or_else(|| "bars".to_string()))
}

#[tauri::command]
pub fn visualizer_set_style(style: String, state: State<'_, AppState>) -> Result<(), String> {
    let conn = state.db.lock();
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('visualizer_style', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [&style],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}