use super::ProgressEvent;
use parking_lot::Mutex;
use rusqlite::Connection;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

pub fn find_ytdlp(conn: &Connection) -> Option<PathBuf> {
    if let Ok(p) = conn.query_row(
        "SELECT value FROM settings WHERE key = 'ytdlp_path'",
        [],
        |r| r.get::<_, String>(0),
    ) {
        if !p.trim().is_empty() {
            let path = PathBuf::from(p.trim());
            if path.exists() {
                return Some(path);
            }
        }
    }

    let exe = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(exe);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }

    let candidates: &[&str] = if cfg!(windows) {
        &[
            r"C:\ProgramData\chocolatey\bin\yt-dlp.exe",
            r"C:\Program Files\yt-dlp\yt-dlp.exe",
        ]
    } else if cfg!(target_os = "macos") {
        &["/opt/homebrew/bin/yt-dlp", "/usr/local/bin/yt-dlp", "/usr/bin/yt-dlp"]
    } else {
        &["/usr/bin/yt-dlp", "/usr/local/bin/yt-dlp", "/snap/bin/yt-dlp"]
    };
    for c in candidates {
        let p = PathBuf::from(c);
        if p.exists() {
            return Some(p);
        }
    }

    None
}

fn has_ffmpeg() -> bool {
    std::process::Command::new("ffmpeg")
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn read_extra_args(db: &Arc<Mutex<Connection>>) -> Option<String> {
    db.lock()
        .query_row(
            "SELECT value FROM settings WHERE key = 'ytdlp_extra_args'",
            [],
            |r| r.get::<_, String>(0),
        )
        .ok()
        .filter(|s| !s.trim().is_empty())
}

fn split_args(s: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quote: Option<char> = None;

    for ch in s.chars() {
        match in_quote {
            Some(q) => {
                if ch == q {
                    in_quote = None;
                } else {
                    current.push(ch);
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    in_quote = Some(ch);
                } else if ch.is_whitespace() {
                    if !current.is_empty() {
                        args.push(std::mem::take(&mut current));
                    }
                } else {
                    current.push(ch);
                }
            }
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

pub async fn run(
    app: AppHandle,
    db: Arc<Mutex<Connection>>,
    id: String,
    url: String,
    download_dir: PathBuf,
) {
    let ytdlp_path = match find_ytdlp(&db.lock()) {
        Some(p) => p,
        None => {
            mark_failed(&app, &db, &id, "yt-dlp not found. Install it or set the path in Settings.".to_string());
            return;
        }
    };

    let _ = std::fs::create_dir_all(&download_dir);
    let output_template = download_dir.join("%(title)s.%(ext)s");
    let output_template_str = output_template.to_string_lossy().into_owned();

    let ffmpeg_available = has_ffmpeg();

    let mut cmd = Command::new(&ytdlp_path);
    cmd.arg("--no-playlist")
        .arg("--newline")
        .arg("--no-warnings")
        .arg("--progress-template")
        .arg("download:PROGRESS:%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s")
        .arg("--print").arg("after_move:filepath")
        .arg("-o").arg(&output_template_str)
        .arg("-f").arg("bestaudio[ext=m4a]/bestaudio[ext=opus]/bestaudio/best");

    if ffmpeg_available {
        cmd.arg("--extract-audio")
            .arg("--audio-format").arg("m4a")
            .arg("--audio-quality").arg("0")
            .arg("--embed-metadata");
    }

    let cookie_setting: Option<String> = db
        .lock()
        .query_row(
            "SELECT value FROM settings WHERE key = 'ytdlp_cookies_from_browser'",
            [],
            |r| r.get(0),
        )
        .ok();
    if let Some(src) = cookie_setting {
        if !src.trim().is_empty() {
            cmd.arg("--cookies-from-browser").arg(src.trim());
        }
    }

    if let Some(extra) = read_extra_args(&db) {
        for arg in split_args(&extra) {
            cmd.arg(arg);
        }
    }

    cmd.arg("--").arg(&url);

    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .kill_on_drop(true);

    {
        let conn = db.lock();
        let _ = conn.execute(
            "UPDATE downloads SET status = 'downloading' WHERE id = ?1",
            [&id],
        );
    }
    let _ = app.emit(
        "download:status",
        ProgressEvent {
            id: id.clone(),
            downloaded_bytes: 0,
            total_bytes: None,
            speed_bps: 0,
            status: "downloading".to_string(),
        },
    );

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            mark_failed(&app, &db, &id, format!("failed to spawn yt-dlp: {}", e));
            return;
        }
    };

    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let mut reader = BufReader::new(stdout).lines();
    let mut stderr_reader = BufReader::new(stderr).lines();

    let stderr_handle = tokio::spawn(async move {
        let mut lines: Vec<String> = Vec::new();
        while let Ok(Some(line)) = stderr_reader.next_line().await {
            eprintln!("[yt-dlp] {}", line);
            lines.push(line);
        }
        lines
    });

    let mut last_filepath: Option<String> = None;

    while let Ok(Some(line)) = reader.next_line().await {
        let progress_rest = line
            .strip_prefix("download:PROGRESS:")
            .or_else(|| line.strip_prefix("PROGRESS:"));
        if let Some(rest) = progress_rest {
            let parts: Vec<&str> = rest.split('|').collect();
            if parts.len() >= 4 {
                let downloaded: i64 = parts[0].parse().unwrap_or(0);
                let total: Option<i64> = parse_opt(parts[1]).or_else(|| parse_opt(parts[2]));
                let speed: Option<f64> = parse_opt(parts[3]);

                let _ = app.emit(
                    "download:progress",
                    ProgressEvent {
                        id: id.clone(),
                        downloaded_bytes: downloaded,
                        total_bytes: total,
                        speed_bps: speed.map(|s| s.max(0.0) as u64).unwrap_or(0),
                        status: "downloading".to_string(),
                    },
                );
            }
        } else if !line.starts_with('[') && !line.starts_with("ERROR:") && !line.trim().is_empty() {
            last_filepath = Some(line);
        }
    }

    let exit_status = child.wait().await;
    let stderr_lines = stderr_handle.await.unwrap_or_default();

    match exit_status {
        Ok(status) if status.success() => {
            let final_path = match last_filepath {
                Some(p) => PathBuf::from(p),
                None => {
                    mark_failed(
                        &app,
                        &db,
                        &id,
                        "yt-dlp succeeded but did not report a file path".to_string(),
                    );
                    return;
                }
            };
            finish_success(&app, &db, &id, final_path);
        }
        Ok(status) => {
            if let Some(fp) = last_filepath.as_deref() {
                let p = PathBuf::from(fp);
                if p.exists() {
                    let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                    if size > 1024 {
                        finish_success(&app, &db, &id, p);
                        return;
                    }
                }
            }
            let msg = build_error_message(&stderr_lines, status.code());
            mark_failed(&app, &db, &id, enhance_error(&msg));
        }
        Err(e) => {
            mark_failed(&app, &db, &id, format!("wait failed: {}", e));
        }
    }
}

fn finish_success(app: &AppHandle, db: &Arc<Mutex<Connection>>, id: &str, final_path: PathBuf) {
    let filename = final_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("download")
        .to_string();
    let size = std::fs::metadata(&final_path).map(|m| m.len() as i64).ok();

    {
        let conn = db.lock();
        let _ = conn.execute(
            "UPDATE downloads SET status='completed', filename=?2, destination=?3, size_bytes=?4, downloaded_bytes=?4, completed_at=unixepoch() WHERE id=?1",
            rusqlite::params![id, filename, final_path.to_string_lossy(), size],
        );
    }
    let _ = app.emit(
        "download:status",
        ProgressEvent {
            id: id.to_string(),
            downloaded_bytes: size.unwrap_or(0),
            total_bytes: size,
            speed_bps: 0,
            status: "completed".to_string(),
        },
    );
}

fn build_error_message(stderr_lines: &[String], exit_code: Option<i32>) -> String {
    if let Some(err) = stderr_lines.iter().rev().find(|l| l.starts_with("ERROR:")) {
        return err.clone();
    }
    let tail: Vec<&str> = stderr_lines
        .iter()
        .rev()
        .filter(|l| !l.trim().is_empty())
        .take(3)
        .map(|s| s.as_str())
        .collect();
    if !tail.is_empty() {
        return tail.into_iter().rev().collect::<Vec<_>>().join(" | ");
    }
    format!("yt-dlp exited with code {:?}", exit_code)
}

fn enhance_error(msg: &str) -> String {
    let lower = msg.to_lowercase();
    if lower.contains("sign in") || lower.contains("bot") || lower.contains("cookies") {
        return format!(
            "{}\n\nHint: YouTube is asking for sign-in. Try setting \"Cookies from browser\" in Settings, or update yt-dlp (yt-dlp -U).",
            msg
        );
    }
    if lower.contains("ffmpeg") || lower.contains("ffprobe") {
        return format!(
            "{}\n\nHint: this error means ffmpeg is missing. Install ffmpeg for format conversion.",
            msg
        );
    }
    if lower.contains("requested format is not available") {
        return format!(
            "{}\n\nHint: the video is unavailable or region-locked.",
            msg
        );
    }
    msg.to_string()
}

fn parse_opt<T: std::str::FromStr>(s: &str) -> Option<T> {
    let s = s.trim();
    if s.is_empty() || s == "NA" || s == "N/A" || s == "None" {
        None
    } else {
        s.parse().ok()
    }
}

fn mark_failed(app: &AppHandle, db: &Arc<Mutex<Connection>>, id: &str, msg: String) {
    {
        let conn = db.lock();
        let _ = conn.execute(
            "UPDATE downloads SET status='failed', error=?2 WHERE id=?1",
            rusqlite::params![id, msg],
        );
    }
    let _ = app.emit(
        "download:status",
        ProgressEvent {
            id: id.to_string(),
            downloaded_bytes: 0,
            total_bytes: None,
            speed_bps: 0,
            status: "failed".to_string(),
        },
    );
}