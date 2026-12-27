use super::ProgressEvent;
use parking_lot::Mutex;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

// ---- Types ----

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BrowserInfo {
    pub key: String,
    pub name: String,
    pub installed: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct YtdlpOptions {
    /// "m4a" | "mp3" | "opus" | "flac" | "wav" | "best"
    pub format: String,
    pub embed_metadata: bool,
    pub embed_thumbnail: bool,
}

impl Default for YtdlpOptions {
    fn default() -> Self {
        Self {
            format: "m4a".to_string(),
            embed_metadata: true,
            embed_thumbnail: false,
        }
    }
}

// ---- Settings read/write ----

pub fn read_options(conn: &Connection) -> YtdlpOptions {
    let get = |key: &str| -> Option<String> {
        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [key],
            |r| r.get(0),
        )
        .ok()
    };
    YtdlpOptions {
        format: get("ytdlp_format").unwrap_or_else(|| "m4a".to_string()),
        embed_metadata: get("ytdlp_embed_metadata")
            .map(|v| v != "false")
            .unwrap_or(true),
        embed_thumbnail: get("ytdlp_embed_thumbnail")
            .map(|v| v == "true")
            .unwrap_or(false),
    }
}

pub fn save_options(conn: &Connection, opts: &YtdlpOptions) -> Result<(), String> {
    let entries: [(&str, String); 3] = [
        ("ytdlp_format", opts.format.clone()),
        ("ytdlp_embed_metadata", opts.embed_metadata.to_string()),
        ("ytdlp_embed_thumbnail", opts.embed_thumbnail.to_string()),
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

// ---- Browser detection ----

fn make(entries: Vec<(&str, &str, Vec<PathBuf>)>) -> Vec<BrowserInfo> {
    entries
        .into_iter()
        .map(|(key, name, paths)| BrowserInfo {
            key: key.to_string(),
            name: name.to_string(),
            installed: paths.iter().any(|p| p.exists()),
        })
        .collect()
}

pub fn detect_browsers() -> Vec<BrowserInfo> {
    #[cfg(windows)]
    {
        detect_browsers_windows()
    }
    #[cfg(target_os = "macos")]
    {
        detect_browsers_macos()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        detect_browsers_linux()
    }
}

#[cfg(windows)]
fn detect_browsers_windows() -> Vec<BrowserInfo> {
    let local = std::env::var("LOCALAPPDATA").ok().map(PathBuf::from);
    let pf = std::env::var("ProgramFiles").ok().map(PathBuf::from);
    let pfx86 = std::env::var("ProgramFiles(x86)").ok().map(PathBuf::from);

    let mut browsers: Vec<(&str, &str, Vec<PathBuf>)> = vec![
        ("chrome",          "Google Chrome",             vec![]),
        ("firefox",         "Firefox",                   vec![]),
        ("firefox-dev",     "Firefox Developer Edition", vec![]),
        ("zen",             "Zen Browser",               vec![]),
        ("edge",            "Microsoft Edge",            vec![]),
        ("brave",           "Brave",                     vec![]),
        ("brave-beta",      "Brave Beta",                vec![]),
        ("brave-nightly",   "Brave Nightly",             vec![]),
        ("brave-origin",    "Brave Origin",              vec![]),
        ("chromium",        "Chromium",                  vec![]),
        ("helium",          "Helium",                    vec![]),
        ("phi",             "Phi",                       vec![]),
        ("opera",           "Opera",                     vec![]),
        ("opera-gx",        "Opera GX",                  vec![]),
        ("opera-developer", "Opera Developer",           vec![]),
        ("vivaldi",         "Vivaldi",                   vec![]),
        ("whale",           "Naver Whale",               vec![]),
    ];

    let fill = |b: &mut (&str, &str, Vec<PathBuf>), subpaths: &[&str]| {
        if let Some(p) = &pf {
            for s in subpaths { b.2.push(p.join(s)); }
        }
        if let Some(p) = &pfx86 {
            for s in subpaths { b.2.push(p.join(s)); }
        }
        if let Some(p) = &local {
            for s in subpaths { b.2.push(p.join(s)); }
        }
    };

    fill(&mut browsers[0], &[
        "Google\\Chrome\\Application\\chrome.exe",
        "Google\\Chrome Beta\\Application\\chrome.exe",
    ]);
    fill(&mut browsers[1], &["Mozilla Firefox\\firefox.exe"]);
    fill(&mut browsers[2], &["Firefox Developer Edition\\firefox.exe"]);
    fill(&mut browsers[3], &[
        "Zen Browser\\zen.exe",
        "Programs\\Zen Browser\\zen.exe",
    ]);
    fill(&mut browsers[4], &["Microsoft\\Edge\\Application\\msedge.exe"]);
    fill(&mut browsers[5], &["BraveSoftware\\Brave-Browser\\Application\\brave.exe"]);
    fill(&mut browsers[6], &["BraveSoftware\\Brave-Browser-Beta\\Application\\brave.exe"]);
    fill(&mut browsers[7], &["BraveSoftware\\Brave-Browser-Nightly\\Application\\brave.exe"]);
    fill(&mut browsers[8], &["BraveSoftware\\Brave-Browser-Origin\\Application\\brave.exe"]);
    fill(&mut browsers[9], &["Chromium\\Application\\chrome.exe"]);
    // Helium — installs under `imput\Helium\Application\` (project is github.com/imputnet/helium).
    // Reuses chrome.exe as its binary name since it's Chromium-based.
    fill(&mut browsers[10], &[
        "imput\\Helium\\Application\\chrome.exe",
        "Programs\\imput\\Helium\\Application\\chrome.exe",
        "Helium\\Application\\chrome.exe",
        "Helium\\helium.exe",
    ]);
    // Phi — installed to Program Files\Phi Browser\. We don't know the exe name
    // for certain; check common Chromium-browser patterns.
    fill(&mut browsers[11], &[
        "Phi Browser\\Application\\chrome.exe",
        "Phi Browser\\Application\\phi.exe",
        "Phi Browser\\Phi.exe",
        "Phi Browser\\phi.exe",
        "Programs\\Phi Browser\\Application\\chrome.exe",
        "Programs\\Phi Browser\\Phi.exe",
        "Programs\\Phi Browser\\phi.exe",
    ]);
    fill(&mut browsers[12], &["Programs\\Opera\\opera.exe"]);
    fill(&mut browsers[13], &["Programs\\Opera GX\\opera.exe"]);
    fill(&mut browsers[14], &["Programs\\Opera Developer\\opera.exe"]);
    fill(&mut browsers[15], &["Vivaldi\\Application\\vivaldi.exe"]);
    fill(&mut browsers[16], &["Naver\\Naver Whale\\Application\\whale.exe"]);

    make(browsers)
}

#[cfg(target_os = "macos")]
fn detect_browsers_macos() -> Vec<BrowserInfo> {
    let apps = PathBuf::from("/Applications");
    let entries: Vec<(&str, &str, Vec<PathBuf>)> = vec![
        ("chrome",          "Google Chrome",           vec![apps.join("Google Chrome.app")]),
        ("firefox",         "Firefox",                 vec![apps.join("Firefox.app")]),
        ("firefox-dev",     "Firefox Developer Edition", vec![apps.join("Firefox Developer Edition.app")]),
        ("zen",             "Zen Browser",             vec![apps.join("Zen Browser.app")]),
        ("edge",            "Microsoft Edge",          vec![apps.join("Microsoft Edge.app")]),
        ("brave",           "Brave",                   vec![apps.join("Brave Browser.app")]),
        ("brave-beta",      "Brave Beta",              vec![apps.join("Brave Browser Beta.app")]),
        ("brave-nightly",   "Brave Nightly",           vec![apps.join("Brave Browser Nightly.app")]),
        ("brave-origin",    "Brave Origin",            vec![apps.join("Brave Browser Origin.app")]),
        ("chromium",        "Chromium",                vec![apps.join("Chromium.app")]),
        ("helium",          "Helium",                  vec![apps.join("Helium.app")]),
        ("phi",             "Phi",                     vec![apps.join("Phi.app")]),
        ("opera",           "Opera",                   vec![apps.join("Opera.app")]),
        ("opera-gx",        "Opera GX",                vec![apps.join("Opera GX.app")]),
        ("opera-developer", "Opera Developer",         vec![apps.join("Opera Developer.app")]),
        ("vivaldi",         "Vivaldi",                 vec![apps.join("Vivaldi.app")]),
        ("whale",           "Naver Whale",             vec![apps.join("Whale.app")]),
        ("safari",          "Safari",                  vec![apps.join("Safari.app")]),
    ];
    make(entries)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn detect_browsers_linux() -> Vec<BrowserInfo> {
    let entries: Vec<(&str, &str, Vec<PathBuf>)> = vec![
        ("chrome",          "Google Chrome",   vec![
            PathBuf::from("/usr/bin/google-chrome"),
            PathBuf::from("/usr/bin/google-chrome-stable"),
        ]),
        ("firefox",         "Firefox",         vec![
            PathBuf::from("/usr/bin/firefox"),
            PathBuf::from("/snap/bin/firefox"),
        ]),
        ("firefox-dev",     "Firefox Developer Edition", vec![
            PathBuf::from("/usr/bin/firefox-developer-edition"),
            PathBuf::from("/opt/firefox-developer-edition/firefox"),
        ]),
        ("zen",             "Zen Browser",     vec![
            PathBuf::from("/usr/bin/zen-browser"),
            PathBuf::from("/opt/zen/zen"),
        ]),
        ("edge",            "Microsoft Edge",  vec![
            PathBuf::from("/usr/bin/microsoft-edge"),
            PathBuf::from("/usr/bin/microsoft-edge-stable"),
        ]),
        ("brave",           "Brave",           vec![
            PathBuf::from("/usr/bin/brave-browser"),
            PathBuf::from("/usr/bin/brave-browser-stable"),
        ]),
        ("brave-beta",      "Brave Beta",      vec![PathBuf::from("/usr/bin/brave-browser-beta")]),
        ("brave-nightly",   "Brave Nightly",   vec![PathBuf::from("/usr/bin/brave-browser-nightly")]),
        ("brave-origin",    "Brave Origin",    vec![PathBuf::from("/usr/bin/brave-browser-origin")]),
        ("chromium",        "Chromium",        vec![
            PathBuf::from("/usr/bin/chromium"),
            PathBuf::from("/usr/bin/chromium-browser"),
            PathBuf::from("/snap/bin/chromium"),
        ]),
        ("helium",          "Helium",          vec![PathBuf::from("/usr/bin/helium-browser")]),
        ("phi",             "Phi",             vec![PathBuf::from("/usr/bin/phi-browser")]),
        ("opera",           "Opera",           vec![PathBuf::from("/usr/bin/opera")]),
        ("opera-gx",        "Opera GX",        vec![PathBuf::from("/usr/bin/opera-gx")]),
        ("opera-developer", "Opera Developer", vec![PathBuf::from("/usr/bin/opera-developer")]),
        ("vivaldi",         "Vivaldi",         vec![
            PathBuf::from("/usr/bin/vivaldi"),
            PathBuf::from("/usr/bin/vivaldi-stable"),
        ]),
        ("whale",           "Naver Whale",     vec![
            PathBuf::from("/usr/bin/whale"),
            PathBuf::from("/usr/bin/naver-whale"),
        ]),
    ];
    make(entries)
}

/// Translate an internal browser key to the value yt-dlp expects.
/// Derivative browsers map to their base key — yt-dlp's default profile
/// for the base key may not match the derivative's channel, in which case
/// the caller should override with `--cookies-from-browser KEY:PATH` in
/// the Advanced arguments section.
fn ytdlp_browser_key(user_key: &str) -> &str {
    match user_key {
        "firefox-dev" | "zen" => "firefox",
        "brave-beta" | "brave-nightly" | "brave-origin" => "brave",
        "opera-gx" | "opera-developer" => "opera",
        "helium" | "phi" => "chromium",
        other => other,
    }
}

// ---- yt-dlp discovery ----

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

// ---- Cookie error detection ----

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

#[allow(clippy::too_many_arguments)]
async fn run_once(
    app: &AppHandle,
    id: &str,
    ytdlp_path: &Path,
    url: &str,
    output_template: &str,
    ffmpeg_available: bool,
    cookies_browser: Option<&str>,
    extra_args: Option<&str>,
    opts: &YtdlpOptions,
) -> AttemptOutcome {
    // Compute effective audio format. Certain combos need forced conversion:
    //  - "wav" can't embed thumbnails
    //  - "best" might yield webm, which can't embed thumbnails without mkvtoolnix
    let mut effective_format = opts.format.clone();
    if opts.embed_thumbnail && (effective_format == "wav" || effective_format == "best") {
        effective_format = "m4a".to_string();
    }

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
        // Always convert to the chosen format EXCEPT when user explicitly
        // chose "best" and no thumbnail is requested.
        if effective_format != "best" {
            cmd.arg("-x")
                .arg("--audio-format").arg(&effective_format)
                .arg("--audio-quality").arg("0");
        }
        if opts.embed_metadata {
            cmd.arg("--embed-metadata");
        }
        if opts.embed_thumbnail {
            cmd.arg("--embed-thumbnail");
        }
    }

    if let Some(b) = cookies_browser {
        let b = b.trim();
        if !b.is_empty() {
            let key = ytdlp_browser_key(b);
            cmd.arg("--cookies-from-browser").arg(key);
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
    let opts = read_options(&db.lock());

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

    let outcome1 = run_once(
        &app, &id, &ytdlp_path, &url, &output_template_str,
        ffmpeg_available,
        cookie_setting.as_deref(),
        extra_args.as_deref(),
        &opts,
    ).await;

    let had_cookies = cookie_setting.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false);
    let final_outcome = if !outcome1.success && had_cookies && is_cookie_error(&outcome1.stderr_lines) {
        eprintln!(
            "[yt-dlp] Cookie extraction failed (browser={:?}), retrying without cookies",
            cookie_setting
        );
        run_once(
            &app, &id, &ytdlp_path, &url, &output_template_str,
            ffmpeg_available,
            None,
            extra_args.as_deref(),
            &opts,
        ).await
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