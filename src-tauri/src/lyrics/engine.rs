use super::providers;
use super::types::{Lyrics, LyricsQuery, ProviderInfo, SyncType};
use crate::metadata;
use rusqlite::Connection;
use std::path::Path;

/// Build a `LyricsQuery` for a given track path, preferring DB metadata
/// and falling back to filesystem tags.
pub fn query_for_path(conn: &Connection, path: &str) -> LyricsQuery {
    if let Ok((id, title, artist, album, duration_ms)) = conn.query_row(
        "SELECT id, title, artist, album, duration_ms FROM tracks WHERE path = ?1",
        [path],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<i64>>(4)?,
            ))
        },
    ) {
        return LyricsQuery {
            path: path.to_string(),
            track_id: Some(id),
            title,
            artist,
            album,
            duration_ms,
        };
    }

    let p = Path::new(path);
    let meta = metadata::read(p);
    LyricsQuery {
        path: path.to_string(),
        track_id: None,
        title: meta
            .as_ref()
            .and_then(|m| m.title.clone())
            .or_else(|| p.file_stem().and_then(|s| s.to_str()).map(str::to_string)),
        artist: meta.as_ref().and_then(|m| m.artist.clone()),
        album: meta.as_ref().and_then(|m| m.album.clone()),
        duration_ms: meta.as_ref().and_then(|m| m.duration_ms),
    }
}

pub fn load_cached(conn: &Connection, path: &str) -> Option<Lyrics> {
    conn.query_row(
        "SELECT content_json FROM lyrics_cache WHERE track_path = ?1",
        [path],
        |r| r.get::<_, String>(0),
    )
    .ok()
    .and_then(|json| serde_json::from_str::<Lyrics>(&json).ok())
}

pub fn store_cached(conn: &Connection, path: &str, lyrics: &Lyrics) -> Result<(), String> {
    let json = serde_json::to_string(lyrics).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO lyrics_cache(track_path, provider_id, sync_type, content_json, fetched_at)
         VALUES (?1, ?2, ?3, ?4, unixepoch())
         ON CONFLICT(track_path) DO UPDATE SET
            provider_id  = excluded.provider_id,
            sync_type    = excluded.sync_type,
            content_json = excluded.content_json,
            fetched_at   = excluded.fetched_at",
        rusqlite::params![
            path,
            lyrics.provider_id,
            sync_type_str(lyrics.sync_type),
            json,
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn clear_cache(conn: &Connection) -> Result<(), String> {
    conn.execute("DELETE FROM lyrics_cache", []).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn sync_type_str(t: SyncType) -> &'static str {
    match t {
        SyncType::Syllable => "syllable",
        SyncType::Word => "word",
        SyncType::Line => "line",
        SyncType::None => "none",
    }
}

/// Read provider config from settings, merging with catalog defaults.
/// Migrates old `lrclib-line` / `lrclib-none` into the merged `lrclib` entry.
pub fn load_provider_config(conn: &Connection) -> Vec<ProviderInfo> {
    let mut providers = providers::catalog_defaults();
    if let Ok(json) = conn.query_row(
        "SELECT value FROM settings WHERE key = 'lyrics_providers'",
        [],
        |r| r.get::<_, String>(0),
    ) {
        if let Ok(stored) = serde_json::from_str::<Vec<ProviderInfo>>(&json) {
            for p in &mut providers {
                if let Some(s) = stored.iter().find(|x| x.id == p.id) {
                    p.enabled = s.enabled;
                    p.priority = s.priority;
                    continue;
                }
                if p.id == "lrclib" {
                    let line = stored.iter().find(|x| x.id == "lrclib-line");
                    let none = stored.iter().find(|x| x.id == "lrclib-none");
                    if line.is_some() || none.is_some() {
                        p.enabled = line.map(|x| x.enabled).unwrap_or(false)
                                 || none.map(|x| x.enabled).unwrap_or(false);
                        p.priority = line.map(|x| x.priority)
                            .unwrap_or(p.priority)
                            .min(none.map(|x| x.priority).unwrap_or(p.priority));
                    }
                }
            }
        }
    }
    providers.sort_by_key(|p| p.priority);
    providers
}

pub fn save_provider_config(conn: &Connection, providers: &[ProviderInfo]) -> Result<(), String> {
    let json = serde_json::to_string(providers).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('lyrics_providers', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [json],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}