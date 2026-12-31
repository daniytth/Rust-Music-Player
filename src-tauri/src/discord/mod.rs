mod activity;
mod artwork;
mod ipc;

use crate::audio::AudioEngine;
use activity::{build_activity, start_ms, PlayerSnapshot};
use ipc::{DiscordConnection, IpcError};
use parking_lot::{Mutex, RwLock};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordConfig {
    pub enabled: bool,
    pub app_id: String,
    pub large_image_key: String,
    pub show_title: bool,
    pub show_artist: bool,
    pub show_album: bool,
    pub show_elapsed: bool,
    pub hide_when_paused: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordStatus {
    pub connected: bool,
    pub username: Option<String>,
    pub error: Option<String>,
}

pub struct DiscordManager {
    status: Arc<RwLock<DiscordStatus>>,
}

impl DiscordManager {
    pub fn new() -> Self {
        Self {
            status: Arc::new(RwLock::new(DiscordStatus {
                connected: false,
                username: None,
                error: None,
            })),
        }
    }

    pub fn get_status(&self) -> DiscordStatus {
        self.status.read().clone()
    }

    pub fn spawn(
        &self,
        app: AppHandle,
        audio: Arc<Mutex<AudioEngine>>,
        db: Arc<Mutex<Connection>>,
    ) {
        let status = self.status.clone();
        tauri::async_runtime::spawn(run_loop(app, audio, db, status));
    }
}

async fn run_loop(
    app: AppHandle,
    audio: Arc<Mutex<AudioEngine>>,
    db: Arc<Mutex<Connection>>,
    status: Arc<RwLock<DiscordStatus>>,
) {
    let mut connection: Option<DiscordConnection> = None;
    let mut last_key: Option<(Option<PathBuf>, bool)> = None;
    let mut last_app_id: Option<String> = None;
    let mut last_start: u64 = 0;
    // Looked up once per track: (path, cover URL).
    let mut cover: (Option<PathBuf>, Option<String>) = (None, None);
    let mut backoff_ms: u64 = 1000;

    loop {
        let cfg = load_config(&db.lock());

        if !cfg.enabled || cfg.app_id.trim().is_empty() {
            if connection.take().is_some() {
                emit_status(&app, &status, false, None, None);
            }
            last_app_id = None;
            last_key = None;
            tokio::time::sleep(Duration::from_secs(2)).await;
            continue;
        }

        if connection.is_some() && last_app_id.as_deref() != Some(cfg.app_id.as_str()) {
            connection = None;
            last_key = None;
        }

        if connection.is_none() {
            match ipc::connect(&cfg.app_id).await {
                Ok(conn) => {
                    let username = conn.username.clone();
                    connection = Some(conn);
                    last_app_id = Some(cfg.app_id.clone());
                    last_key = None;
                    backoff_ms = 1000;
                    emit_status(&app, &status, true, Some(username), None);
                }
                Err(e) => {
                    if !matches!(e, IpcError::NoDiscord) {
                        emit_status(&app, &status, false, None, Some(format!("{e}")));
                    } else {
                        emit_status(&app, &status, false, None, None);
                    }
                    tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
                    backoff_ms = (backoff_ms * 2).min(30_000);
                    continue;
                }
            }
        }

        let mut snapshot = snapshot_player(&audio, &db);
        let key = (snapshot.path.clone(), snapshot.playing);
        // The start time only moves if the user seeks (or changes speed).
        let start = start_ms(&snapshot);
        let seeked = snapshot.playing && start.abs_diff(last_start) > 2000;
        let should_update = match &last_key {
            Some(k) => k != &key || seeked,
            None => true,
        };

        if should_update {
            if cover.0 != snapshot.path {
                cover = (snapshot.path.clone(), find_cover(&db, &snapshot).await);
            }
            snapshot.cover_url = cover.1.clone();

            if let Some(conn) = connection.as_mut() {
                let result = apply_presence(conn, &snapshot, &cfg).await;
                match result {
                    Ok(()) => {
                        last_key = Some(key);
                        last_start = start;
                    }
                    Err(e) => {
                        connection = None;
                        last_key = None;
                        last_app_id = None;
                        emit_status(&app, &status, false, None, Some(format!("{e}")));
                        continue;
                    }
                }
            }
        }

        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

async fn find_cover(db: &Arc<Mutex<Connection>>, snapshot: &PlayerSnapshot) -> Option<String> {
    let path = snapshot.path.as_ref()?;
    // The lock is released at the end of this statement, before any network request.
    let downloaded = artwork::downloaded_from(&db.lock(), &path.to_string_lossy());
    if downloaded.is_some() {
        return downloaded;
    }
    let title = match &snapshot.title {
        Some(title) => title.clone(),
        None => path.file_stem()?.to_string_lossy().into_owned(),
    };
    artwork::search(snapshot.artist.as_deref(), &title).await
}

async fn apply_presence(
    conn: &mut DiscordConnection,
    snapshot: &PlayerSnapshot,
    cfg: &DiscordConfig,
) -> Result<(), IpcError> {
    match build_activity(snapshot, cfg) {
        Some(activity) => conn.set_activity(activity).await,
        None => conn.clear_activity().await,
    }
}

fn emit_status(
    app: &AppHandle,
    rwlock: &Arc<RwLock<DiscordStatus>>,
    connected: bool,
    username: Option<String>,
    error: Option<String>,
) {
    let status = DiscordStatus { connected, username, error };
    *rwlock.write() = status.clone();
    let _ = app.emit("discord:status", status);
}

fn snapshot_player(
    audio: &Arc<Mutex<AudioEngine>>,
    db: &Arc<Mutex<Connection>>,
) -> PlayerSnapshot {
    let engine = audio.lock();
    let Some(path) = engine.loaded_path().map(|p| p.to_path_buf()) else {
        return PlayerSnapshot::stopped();
    };
    let playing = engine.is_playing();
    let position_ms = engine.position().as_millis() as u64;
    let speed = engine.speed();
    drop(engine);

    let conn = db.lock();
    let (title, artist, album, duration_ms) = conn
        .query_row(
            "SELECT title, artist, album, duration_ms FROM tracks WHERE path = ?1",
            [path.to_string_lossy().as_ref()],
            |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<i64>>(3)?.map(|d| d.max(0) as u64),
                ))
            },
        )
        .unwrap_or((None, None, None, None));

    PlayerSnapshot {
        path: Some(path),
        playing,
        position_ms,
        duration_ms,
        speed,
        cover_url: None,
        title,
        artist,
        album,
    }
}

pub fn load_config(conn: &Connection) -> DiscordConfig {
    let get = |key: &str| -> Option<String> {
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [key],
            |r| r.get(0),
        )
        .ok()
    };

    DiscordConfig {
        enabled: get("discord_enabled").map(|v| v == "true").unwrap_or(false),
        app_id: get("discord_app_id").unwrap_or_default(),
        large_image_key: get("discord_large_image_key")
            .unwrap_or_else(|| "music".to_string()),
        show_title: get("discord_show_title").map(|v| v != "false").unwrap_or(true),
        show_artist: get("discord_show_artist").map(|v| v != "false").unwrap_or(true),
        show_album: get("discord_show_album").map(|v| v != "false").unwrap_or(true),
        show_elapsed: get("discord_show_elapsed").map(|v| v != "false").unwrap_or(true),
        hide_when_paused: get("discord_hide_when_paused")
            .map(|v| v == "true")
            .unwrap_or(false),
    }
}

pub fn save_config(conn: &Connection, cfg: &DiscordConfig) -> Result<(), String> {
    let entries: [(&str, String); 8] = [
        ("discord_enabled", cfg.enabled.to_string()),
        ("discord_app_id", cfg.app_id.clone()),
        ("discord_large_image_key", cfg.large_image_key.clone()),
        ("discord_show_title", cfg.show_title.to_string()),
        ("discord_show_artist", cfg.show_artist.to_string()),
        ("discord_show_album", cfg.show_album.to_string()),
        ("discord_show_elapsed", cfg.show_elapsed.to_string()),
        ("discord_hide_when_paused", cfg.hide_when_paused.to_string()),
    ];
    for (k, v) in entries {
        conn.execute(
            "INSERT INTO settings(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            rusqlite::params![k, v],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}