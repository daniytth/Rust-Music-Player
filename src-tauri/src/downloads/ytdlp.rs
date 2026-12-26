use super::ProgressEvent;
use parking_lot::Mutex;
use rusqlite::Connection;
use serde::Serialize;
use std::path::{Path, PathBuf};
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

fn read_cookie_setting(db: &Arc<Mutex<Connection>>) -> Option<String> {
    db.lock()
        .query_row(
            "SELECT value FROM settings WHERE key = 'ytdlp_cookies_from_browser'",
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
                if ch == q { in_quote = None; } else { current.push(ch); }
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

// ---- Browser detection ----

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BrowserInfo {
    /// Value to pass to `--cookies-from-browser` (e.g. "chrome", "firefox").
    pub key: String,
    /// Human-readable name.
    pub name: String,
    /// Whether an executable for this browser appears to be installed.
    pub installed: bool,
}

pub fn detect_browsers() -> Vec<BrowserInfo> {
    let candidates: Vec<(&str, &str, Vec<PathBuf>)> = if cfg!(windows) {
        let local = std::env::var("LOCALAPPDATA").ok().map(PathBuf::from);
        let program_files = std::env::var("ProgramFiles").ok().map(PathBuf::from);
        let program_files_x86 = std::env::var("ProgramFiles(x86)").ok().map(PathBuf::from);

        let mut chrome = Vec::new();
        let mut firefox = Vec::new();
        let mut edge = Vec::new();
        let mut brave = Vec::new();
        let mut chromium = Vec::new();
        let mut opera = Vec::new();
        let mut vivaldi = Vec::new();

        if let Some(pf) = &program_files {
            chrome.push(pf.join("Google\\Chrome\\Application\\chrome.exe"));
            firefox.push(pf.join("Mozilla Firefox\\firefox.exe"));
            brave.push(pf.join("BraveSoftware\\Brave-Browser\\Application\\brave.exe"));
            chromium.push(pf.join("Chromium\\Application\\chrome.exe"));
        }
        if let Some(pfx86) = &program_files_x86 {
            chrome.push(pfx86.join("Google\\Chrome\\Application\\chrome.exe"));
            firefox.push(pfx86.join("Mozilla Firefox\\firefox.exe"));
            edge.push(pfx86.join("Microsoft\\Edge\\Application\\msedge.exe"));
        }
        if let Some(la) = &local {
            chrome.push(la.join("Google\\Chrome\\Application\\chrome.exe"));
            opera.push(la.join("Programs\\Opera\\launcher.exe"));
            vivaldi.push(la.join("Vivaldi\\Application\\vivaldi.exe"));
        }

        vec![
            ("chrome", "Google Chrome", chrome),
            ("firefox", "Firefox", firefox),
            ("edge", "Microsoft Edge", edge),
            ("brave", "Brave", brave),
            ("chromium", "Chromium", chromium),
            ("opera", "Opera", opera),
            ("vivaldi", "Vivaldi", vivaldi),
        ]
    } else if cfg!(target_os = "macos") {
        vec![
            ("chrome", "Google Chrome", vec![PathBuf::from("/Applications/Google Chrome.app")]),
            ("firefox", "Firefox", vec![PathBuf::from("/Applications/Firefox.app")]),
            ("edge", "Microsoft Edge", vec![PathBuf::from("/Applications/Microsoft Edge.app")]),
            ("brave", "Brave", vec![PathBuf::from("/Applications/Brave Browser.app")]),
            ("chromium", "Chromium", vec![PathBuf::from("/Applications/Chromium.app")]),
            ("opera", "Opera", vec![PathBuf::from("/Applications/Opera.app")]),
            ("vivaldi", "Vivaldi", vec![PathBuf::from("/Applications/Vivaldi.app")]),
            ("safari", "Safari", vec![PathBuf::from("/Applications/Safari.app")]),
        ]
    } else {
        vec![
            ("chrome", "Google Chrome", vec![
                PathBuf::from("/usr/bin/google-chrome"),
                PathBuf::from("/usr/bin/google-chrome-stable"),
            ]),
            ("firefox", "Firefox", vec![
                PathBuf::from("/usr/bin/firefox"),
                PathBuf::from("/snap/bin/firefox"),
            ]),
            ("chromium", "Chromium", vec![
                PathBuf::from("/usr/bin/chromium"),
                PathBuf::from("/usr/bin/chromium-browser"),
                PathBuf::from("/snap/bin/chromium"),
            ]),
            ("brave", "Brave", vec![PathBuf::from("/usr/bin/brave-browser")]),
            ("edge", "Microsoft Edge", vec![PathBuf::from("/usr/bin/microsoft-edge")]),
            ("opera", "Opera", vec![PathBuf::from("/usr/bin/opera")]),
            ("vivaldi", "Vivaldi", vec![PathBuf::from("/usr/bin/vivaldi")]),
        ]
    };

    candidates
        .into_iter()
        .map(|(key, name, paths)| BrowserInfo {
            key: key.to_string(),
            name: name.to_string(),
            installed: paths.iter().any(|p| p.exists()),
        })
        .collect()
}

// ---- Cookie error detection ----

/// Detect whether a yt-dlp stderr log looks like a cookie-extraction failure.
/// Conservative — only matches well-known yt-dlp messages so we don't retry
/// for unrelated failures.
fn is_cookie_error(stderr_lines: &[String]) -> bool {
    let joined = stderr_lines.join("\n").to_lowercase();
    if joined.contains("failed to decrypt") {
        return true;
    }
    if joined.contains("cookie") && joined.contains("failed to extract") {
        return true;
    }
    if joined.contains("cookies database") || joined.contains("cookie database") {
        return true;
    }
    if joined.contains("cookie") && (
        joined.contains("permission denied")
            || joined.contains("could not find")
            || joined.contains("not found")
            || joined.contains("database is locked")
            || joined.contains("unable to open")
    ) {
        return true;
    }
    false
}

// ---- Attempt outcome ----

struct AttemptOutcome {
    success: bool,
    filepath: Option<String>,
    stderr_lines: Vec<String>,
    exit_code: Option<i32>,
}

async fn run_once(
    app: &AppHandle,
    id: &str,
    ytdlp_path: &Path,
    url: &str,
    output_template: &str,
    ffmpeg_available: bool,
    cookies_browser: Option<&str>,
    extra_args: Option<&str>,
) -> AttemptOutcome {
    let mut cmd = Command::new(ytdlp_path);
    cmd.arg("--no-playlist")
        .arg("--newline")
        .arg("--no-warnings")
        .arg("--progress-template")
        .arg("download:PROGRESS:%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s")
        .arg("--print").arg("after_move:filepath")
        .arg("-o").arg(output_template)
        .arg("-f").arg("bestaudio[ext=m4a]/bestaudio[ext=opus]/bestaudio/best");

    if ffmpeg_available {
        cmd.arg("--extract-audio")
            .arg("--audio-format").arg("m4a")
            .arg("--audio-quality").arg("0")
            .arg("--embed-metadata");
    }

    if let Some(b) = cookies_browser {
        if !b.trim().is_empty() {
            cmd.arg("--cookies-from-browser").arg(b.trim());
        }
    }

    if let Some(extra) = extra_args {
        for arg in split_args(extra) {
            cmd.arg(arg);
        }
    }

    cmd.arg("--").arg(url);

    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .kill_on_drop(true);

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return AttemptOutcome {
                success: false,
                filepath: None,
                stderr_lines: vec![format!("failed to spawn yt-dlp: {}", e)],
                exit_code: None,
            };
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
                        id: id.to_string(),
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
        Ok(s) => AttemptOutcome {
            success: s.success(),
            filepath: last_filepath,
            stderr_lines,
            exit_code: s.code(),
        },
        Err(e) => AttemptOutcome {
            success: false,
            filepath: last_filepath,
            stderr_lines: vec![format!("wait failed: {}", e)],
            exit_code: None,
        },
    }
}

/// Interpret an AttemptOutcome as final success or failure, including the
/// "postprocessing failed but file exists" fallback.
fn interpret_outcome(outcome: &AttemptOutcome) -> Result<PathBuf, String> {
    if outcome.success {
        return match &outcome.filepath {
            Some(fp) => Ok(PathBuf::from(fp)),
            None => Err("yt-dlp succeeded but did not report a file path".to_string()),
        };
    }
    if let Some(fp) = &outcome.filepath {
        let p = PathBuf::from(fp);
        if p.exists() {
            let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            if size > 1024 {
                return Ok(p);
            }
        }
    }
    Err(build_error_message(&outcome.stderr_lines, outcome.exit_code))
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
    let cookie_setting = read_cookie_setting(&db);
    let extra_args = read_extra_args(&db);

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

    // Attempt 1: with cookies if configured
    let outcome1 = run_once(
        &app, &id, &ytdlp_path, &url, &output_template_str,
        ffmpeg_available,
        cookie_setting.as_deref(),
        extra_args.as_deref(),
    ).await;

    // Retry without cookies if the failure looks cookie-related
    let had_cookies = cookie_setting.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false);
    let final_outcome = if !outcome1.success && had_cookies && is_cookie_error(&outcome1.stderr_lines) {
        eprintln!(
            "[yt-dlp] Cookie extraction failed (browser={:?}), retrying without cookies",
            cookie_setting
        );
        let outcome2 = run_once(
            &app, &id, &ytdlp_path, &url, &output_template_str,
            ffmpeg_available,
            None,
            extra_args.as_deref(),
        ).await;

        // If both failed, prefer the retry's error if the original was just
        // a cookie error — the retry likely hit the real blocker (e.g. video
        // requires auth).
        if !outcome2.success && !is_cookie_error(&outcome2.stderr_lines) {
            outcome2
        } else {
            outcome2
        }
    } else {
        outcome1
    };

    match interpret_outcome(&final_outcome) {
        Ok(final_path) => finish_success(&app, &db, &id, final_path),
        Err(err) => {
            let msg = if had_cookies && is_cookie_error(&final_outcome.stderr_lines) {
                format!(
                    "{}\n\nCookie extraction from the configured browser failed, and \
                     retrying without cookies also failed. Try: (1) close the browser \
                     and retry, (2) pick a different browser in Settings, or (3) clear \
                     'Cookies from browser' to download without auth (public content only).",
                    err
                )
            } else {
                enhance_error(&err)
            };
            mark_failed(&app, &db, &id, msg);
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