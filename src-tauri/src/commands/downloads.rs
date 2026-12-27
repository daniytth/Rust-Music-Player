use crate::downloads::{is_youtube_url, validate_url, ytdlp, DownloadManager, DownloadRow};
use crate::AppState;
use reqwest::Url;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

#[tauri::command]
pub async fn download_start(
    url: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    let parsed = Url::parse(&url).map_err(|e| format!("invalid URL: {}", e))?;

    if is_youtube_url(&parsed) {
        let has_ytdlp = {
            let conn = state.db.lock();
            ytdlp::find_ytdlp(&conn).is_some()
        };
        if !has_ytdlp {
            return Err(
                "yt-dlp is not installed. Install it (e.g. `pip install yt-dlp`, \
                 `brew install yt-dlp`, or download from https://github.com/yt-dlp/yt-dlp/releases) \
                 and set its path in Settings."
                    .to_string(),
            );
        }
    } else {
        validate_url(&parsed).await?;
    }

    let download_dir = resolve_download_dir(&state, &app);
    std::fs::create_dir_all(&download_dir).map_err(|e| e.to_string())?;

    let id = Uuid::new_v4().to_string();

    {
        let conn = state.db.lock();
        conn.execute(
            "INSERT INTO downloads(id, url, destination, status)
             VALUES (?1, ?2, ?3, 'queued')",
            rusqlite::params![id, parsed.as_str(), download_dir.to_string_lossy()],
        )
        .map_err(|e| e.to_string())?;
    }

    DownloadManager::start(state.downloads.clone(), id.clone(), parsed, download_dir);
    Ok(id)
}

#[tauri::command]
pub fn download_pause(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.downloads.pause(&id);
    Ok(())
}

#[tauri::command]
pub fn download_resume(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let url_str: String = {
        let conn = state.db.lock();
        conn.query_row("SELECT url FROM downloads WHERE id = ?1", [&id], |r| r.get(0))
            .map_err(|e| e.to_string())?
    };
    let parsed = Url::parse(&url_str).map_err(|e| e.to_string())?;

    if is_youtube_url(&parsed) {
        let has_ytdlp = {
            let conn = state.db.lock();
            ytdlp::find_ytdlp(&conn).is_some()
        };
        if !has_ytdlp {
            return Err("yt-dlp is not installed".to_string());
        }
        return DownloadManager::resume(state.downloads.clone(), &id);
    }

    let state_arc = state.downloads.clone();
    tauri::async_runtime::spawn(async move {
        if validate_url(&parsed).await.is_ok() {
            let _ = DownloadManager::resume(state_arc, &id);
        }
    });
    Ok(())
}

#[tauri::command]
pub fn download_cancel(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.downloads.cancel(&id)
}

#[tauri::command]
pub fn download_remove(id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.downloads.remove(&id)
}

#[tauri::command]
pub fn download_list(state: State<'_, AppState>) -> Result<Vec<DownloadRow>, String> {
    let conn = state.db.lock();
    let mut stmt = conn
        .prepare(
            "SELECT id, url, filename, destination, size_bytes, downloaded_bytes,
                    status, error, started_at, completed_at
             FROM downloads ORDER BY started_at DESC LIMIT 500",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<DownloadRow> = stmt
        .query_map([], |r| {
            Ok(DownloadRow {
                id: r.get(0)?,
                url: r.get(1)?,
                filename: r.get(2)?,
                destination: r.get(3)?,
                size_bytes: r.get(4)?,
                downloaded_bytes: r.get(5)?,
                status: r.get(6)?,
                error: r.get(7)?,
                started_at: r.get(8)?,
                completed_at: r.get(9)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(rows)
}

#[tauri::command]
pub fn download_get(
    id: String,
    state: State<'_, AppState>,
) -> Result<Option<DownloadRow>, String> {
    let conn = state.db.lock();
    Ok(conn
        .query_row(
            "SELECT id, url, filename, destination, size_bytes, downloaded_bytes,
                    status, error, started_at, completed_at
             FROM downloads WHERE id = ?1",
            [&id],
            |r| {
                Ok(DownloadRow {
                    id: r.get(0)?,
                    url: r.get(1)?,
                    filename: r.get(2)?,
                    destination: r.get(3)?,
                    size_bytes: r.get(4)?,
                    downloaded_bytes: r.get(5)?,
                    status: r.get(6)?,
                    error: r.get(7)?,
                    started_at: r.get(8)?,
                    completed_at: r.get(9)?,
                })
            },
        )
        .ok())
}

#[tauri::command]
pub fn download_open_folder(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let dest: String = {
        let conn = state.db.lock();
        conn.query_row(
            "SELECT destination FROM downloads WHERE id = ?1",
            [&id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?
    };
    let path = Path::new(&dest);
    let folder = path.parent().ok_or("destination has no parent")?;
    open_in_file_manager(folder);
    Ok(())
}

#[tauri::command]
pub fn download_get_dir(state: State<'_, AppState>, app: AppHandle) -> Result<String, String> {
    Ok(resolve_download_dir(&state, &app).to_string_lossy().into_owned())
}

#[tauri::command]
pub fn download_set_dir(dir: String, state: State<'_, AppState>) -> Result<(), String> {
    let conn = state.db.lock();
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('download_dir', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [&dir],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

// ---- yt-dlp settings ----

#[tauri::command]
pub fn ytdlp_get_path(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let conn = state.db.lock();
    Ok(ytdlp::find_ytdlp(&conn).map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn ytdlp_set_path(path: String, state: State<'_, AppState>) -> Result<(), String> {
    let conn = state.db.lock();
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('ytdlp_path', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [&path],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn ytdlp_get_cookies_from_browser(
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let conn = state.db.lock();
    Ok(conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'ytdlp_cookies_from_browser'",
            [],
            |r| r.get::<_, String>(0),
        )
        .ok())
}

#[tauri::command]
pub fn ytdlp_set_cookies_from_browser(
    browser: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let conn = state.db.lock();
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('ytdlp_cookies_from_browser', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [&browser],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn ytdlp_get_extra_args(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let conn = state.db.lock();
    Ok(conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'ytdlp_extra_args'",
            [],
            |r| r.get::<_, String>(0),
        )
        .ok())
}

#[tauri::command]
pub fn ytdlp_set_extra_args(args: String, state: State<'_, AppState>) -> Result<(), String> {
    let conn = state.db.lock();
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('ytdlp_extra_args', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [&args],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn resolve_download_dir(state: &State<'_, AppState>, app: &AppHandle) -> PathBuf {
    let stored: Option<String> = {
        let conn = state.db.lock();
        conn.query_row(
            "SELECT value FROM settings WHERE key = 'download_dir'",
            [],
            |r| r.get(0),
        )
        .ok()
    };
    if let Some(dir) = stored {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    let base = app
        .path()
        .download_dir()
        .or_else(|_| app.path().app_data_dir())
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("DesktopMusicPlayer")
}

fn open_in_file_manager(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = path;
    }
}

#[tauri::command]
pub fn ytdlp_available_browsers() -> Result<Vec<ytdlp::BrowserInfo>, String> {
    Ok(ytdlp::detect_browsers())
}

#[tauri::command]
pub fn ytdlp_get_options(state: State<'_, AppState>) -> Result<ytdlp::YtdlpOptions, String> {
    let conn = state.db.lock();
    Ok(ytdlp::read_options(&conn))
}

#[tauri::command]
pub fn ytdlp_set_options(
    options: ytdlp::YtdlpOptions,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let conn = state.db.lock();
    ytdlp::save_options(&conn, &options)
}