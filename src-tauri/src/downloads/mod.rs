pub mod ytdlp;

use parking_lot::Mutex;
use reqwest::Url;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRow {
    pub id: String,
    pub url: String,
    pub filename: String,
    pub destination: String,
    pub size_bytes: Option<i64>,
    pub downloaded_bytes: i64,
    pub status: String,
    pub error: Option<String>,
    pub started_at: i64,
    pub completed_at: Option<i64>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub id: String,
    pub downloaded_bytes: i64,
    pub total_bytes: Option<i64>,
    pub speed_bps: u64,
    pub status: String,
}

pub fn is_youtube_url(url: &Url) -> bool {
    url.host_str()
        .map(|h| {
            let h = h.to_ascii_lowercase();
            h.ends_with("youtube.com")
                || h.ends_with("youtu.be")
                || h.ends_with("youtube-nocookie.com")
        })
        .unwrap_or(false)
}

pub struct DownloadManager {
    db: Arc<Mutex<Connection>>,
    http: reqwest::Client,
    app: AppHandle,
    active: Mutex<HashMap<String, tauri::async_runtime::JoinHandle<()>>>,
}

impl DownloadManager {
    pub fn new(db: Arc<Mutex<Connection>>, app: AppHandle) -> Self {
        let http = reqwest::Client::builder()
            .user_agent("DesktopMusicPlayer/0.6.0")
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 10 {
                    return attempt.error("too many redirects");
                }
                match attempt.url().scheme() {
                    "http" | "https" => attempt.follow(),
                    _ => attempt.error("redirect to non-http scheme"),
                }
            }))
            .build()
            .expect("failed to build HTTP client");
        Self {
            db,
            http,
            app,
            active: Mutex::new(HashMap::new()),
        }
    }

    pub fn start(this: Arc<Self>, id: String, url: Url, download_dir: PathBuf) {
        let this2 = Arc::clone(&this);
        let id_for_task = id.clone();
        let handle = tauri::async_runtime::spawn(async move {
            this2.run_download(id_for_task, url, download_dir).await;
        });
        this.active.lock().insert(id, handle);
    }

    pub fn resume(this: Arc<Self>, id: &str) -> Result<(), String> {
        let (url_str, dest_str) = {
            let conn = this.db.lock();
            conn.query_row(
                "SELECT url, destination FROM downloads WHERE id = ?1",
                [id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .map_err(|e| format!("download not found: {}", e))?
        };
        let url = Url::parse(&url_str).map_err(|e| e.to_string())?;
        let download_dir = Path::new(&dest_str)
            .parent()
            .map(PathBuf::from)
            .ok_or("no parent directory")?;
        let this2 = Arc::clone(&this);
        let id_owned = id.to_string();
        let handle = tauri::async_runtime::spawn(async move {
            this2.run_download(id_owned, url, download_dir).await;
        });
        this.active.lock().insert(id.to_string(), handle);
        Ok(())
    }

    pub fn pause(&self, id: &str) {
        if let Some(handle) = self.active.lock().remove(id) {
            handle.abort();
        }
        let conn = self.db.lock();
        let _ = conn.execute(
            "UPDATE downloads SET status = 'paused'
             WHERE id = ?1 AND status IN ('downloading','queued')",
            [id],
        );
        let _ = self.app.emit(
            "download:status",
            ProgressEvent {
                id: id.to_string(),
                downloaded_bytes: 0,
                total_bytes: None,
                speed_bps: 0,
                status: "paused".to_string(),
            },
        );
    }

    pub fn cancel(&self, id: &str) -> Result<(), String> {
        if let Some(handle) = self.active.lock().remove(id) {
            handle.abort();
        }
        let dest: Option<String> = self
            .db
            .lock()
            .query_row(
                "SELECT destination FROM downloads WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .ok();
        if let Some(dest) = dest {
            if !dest.is_empty() {
                let _ = std::fs::remove_file(&dest);
            }
        }
        let conn = self.db.lock();
        conn.execute(
            "UPDATE downloads SET status = 'cancelled', error = 'cancelled by user' WHERE id = ?1",
            [id],
        )
        .map_err(|e| e.to_string())?;
        drop(conn);
        let _ = self.app.emit(
            "download:status",
            ProgressEvent {
                id: id.to_string(),
                downloaded_bytes: 0,
                total_bytes: None,
                speed_bps: 0,
                status: "cancelled".to_string(),
            },
        );
        Ok(())
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        if self.active.lock().contains_key(id) {
            return Err("download is still active; cancel it first".to_string());
        }
        let conn = self.db.lock();
        conn.execute("DELETE FROM downloads WHERE id = ?1", [id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    async fn run_download(self: Arc<Self>, id: String, url: Url, download_dir: PathBuf) {
        if is_youtube_url(&url) {
            ytdlp::run(
                self.app.clone(),
                self.db.clone(),
                id.clone(),
                url.to_string(),
                download_dir,
            )
            .await;
            self.active.lock().remove(&id);
            return;
        }

        let _ = std::fs::create_dir_all(&download_dir);

        let url_filename = url
            .path_segments()
            .and_then(|mut s| s.next_back())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| "download".to_string());
        let initial_path = download_dir.join(sanitize_filename(&url_filename));

        let existing_size = tokio::fs::metadata(&initial_path)
            .await
            .map(|m| m.len())
            .unwrap_or(0);

        let mut req = self.http.get(url.clone());
        if existing_size > 0 {
            req = req.header("Range", format!("bytes={}-", existing_size));
        }

        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                self.mark_failed(&id, format!("request failed: {}", e));
                return;
            }
        };

        let status_code = resp.status().as_u16();
        if status_code != 200 && status_code != 206 {
            self.mark_failed(&id, format!("HTTP {}", status_code));
            return;
        }

        let filename = resp
            .headers()
            .get(reqwest::header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .and_then(parse_content_disposition)
            .unwrap_or(url_filename);
        let filename = sanitize_filename(&filename);
        let final_path = ensure_unique_path(&download_dir, &filename);

        let resuming = status_code == 206 && existing_size > 0 && final_path == initial_path;

        let total_bytes = resp
            .content_length()
            .map(|l| l as i64)
            .map(|t| if resuming { t + existing_size as i64 } else { t });

        let mut file = match if resuming {
            tokio::fs::OpenOptions::new()
                .append(true)
                .open(&final_path)
                .await
        } else {
            tokio::fs::File::create(&final_path).await
        } {
            Ok(f) => f,
            Err(e) => {
                self.mark_failed(&id, format!("failed to open file: {}", e));
                return;
            }
        };

        let starting_bytes = if resuming { existing_size } else { 0 };

        {
            let conn = self.db.lock();
            let _ = conn.execute(
                "UPDATE downloads
                 SET status='downloading', filename=?2, destination=?3, size_bytes=?4
                 WHERE id=?1",
                rusqlite::params![id, filename, final_path.to_string_lossy(), total_bytes],
            );
        }

        let _ = self.app.emit(
            "download:status",
            ProgressEvent {
                id: id.clone(),
                downloaded_bytes: starting_bytes as i64,
                total_bytes,
                speed_bps: 0,
                status: "downloading".to_string(),
            },
        );

        let mut downloaded = starting_bytes;
        let session_start = Instant::now();
        let mut last_emit = Instant::now();
        let mut resp = resp;

        loop {
            match resp.chunk().await {
                Ok(Some(bytes)) => {
                    if let Err(e) = file.write_all(&bytes).await {
                        self.mark_failed(&id, format!("write failed: {}", e));
                        return;
                    }
                    downloaded += bytes.len() as u64;

                    if last_emit.elapsed() > Duration::from_millis(250) {
                        let elapsed = session_start.elapsed().as_secs_f64();
                        let speed = if elapsed > 0.0 {
                            ((downloaded - starting_bytes) as f64 / elapsed) as u64
                        } else {
                            0
                        };
                        let _ = self.app.emit(
                            "download:progress",
                            ProgressEvent {
                                id: id.clone(),
                                downloaded_bytes: downloaded as i64,
                                total_bytes,
                                speed_bps: speed,
                                status: "downloading".to_string(),
                            },
                        );
                        last_emit = Instant::now();
                    }
                }
                Ok(None) => {
                    let _ = file.flush().await;
                    {
                        let conn = self.db.lock();
                        let _ = conn.execute(
                            "UPDATE downloads
                             SET status='completed', downloaded_bytes=?2, size_bytes=?2, completed_at=unixepoch()
                             WHERE id=?1",
                            rusqlite::params![id, downloaded as i64],
                        );
                    }
                    let _ = self.app.emit(
                        "download:status",
                        ProgressEvent {
                            id: id.clone(),
                            downloaded_bytes: downloaded as i64,
                            total_bytes: Some(downloaded as i64),
                            speed_bps: 0,
                            status: "completed".to_string(),
                        },
                    );
                    self.active.lock().remove(&id);
                    return;
                }
                Err(e) => {
                    self.mark_failed(&id, format!("stream error: {}", e));
                    return;
                }
            }
        }
    }

    fn mark_failed(&self, id: &str, msg: String) {
        {
            let conn = self.db.lock();
            let _ = conn.execute(
                "UPDATE downloads SET status='failed', error=?2 WHERE id=?1",
                rusqlite::params![id, msg],
            );
        }
        let _ = self.app.emit(
            "download:status",
            ProgressEvent {
                id: id.to_string(),
                downloaded_bytes: 0,
                total_bytes: None,
                speed_bps: 0,
                status: "failed".to_string(),
            },
        );
        self.active.lock().remove(id);
    }
}

// ---- URL safety ----

pub async fn validate_url(url: &Url) -> Result<(), String> {
    match url.scheme() {
        "http" | "https" => {}
        _ => return Err("only http and https URLs are allowed".to_string()),
    }
    let host = url.host_str().ok_or("URL has no host")?;
    if host.eq_ignore_ascii_case("localhost") {
        return Err("localhost is not allowed".to_string());
    }
    let port = url
        .port()
        .unwrap_or(if url.scheme() == "https" { 443 } else { 80 });
    let addrs: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|e| format!("DNS lookup failed: {}", e))?
        .collect();
    if addrs.is_empty() {
        return Err("host did not resolve".to_string());
    }
    for addr in &addrs {
        if is_private_ip(addr.ip()) {
            return Err(format!("URL resolves to private address {}", addr.ip()));
        }
    }
    Ok(())
}

fn is_private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_private_v4(v4),
        IpAddr::V6(v6) => is_private_v6(v6),
    }
}

fn is_private_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || (o[0] == 100 && (o[1] & 0xC0) == 64)
}

fn is_private_v6(ip: Ipv6Addr) -> bool {
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_unique_local()
        || ip.is_unicast_link_local()
        || ip.is_multicast()
}

pub fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control()
                || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim_start_matches('.').trim();
    let cleaned: String = cleaned.chars().take(200).collect();
    if cleaned.is_empty() {
        "download".to_string()
    } else {
        cleaned
    }
}

fn ensure_unique_path(dir: &Path, filename: &str) -> PathBuf {
    let base = dir.join(filename);
    if !base.exists() {
        return base;
    }
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(filename);
    let ext = Path::new(filename).extension().and_then(|s| s.to_str());
    for i in 1..10000 {
        let candidate = match ext {
            Some(e) => dir.join(format!("{} ({}).{}", stem, i, e)),
            None => dir.join(format!("{} ({})", stem, i)),
        };
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(format!("{}-{}", std::process::id(), filename))
}

fn parse_content_disposition(header: &str) -> Option<String> {
    for part in header.split(';') {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix("filename=") {
            return Some(rest.trim_matches('"').to_string());
        }
    }
    None
}