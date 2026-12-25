use crate::metadata;
use rusqlite::Connection;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

const AUDIO_EXTS: &[&str] = &["mp3","m4a","aac","flac","wav","ogg","opus"];

#[derive(Serialize, Debug)]
pub struct ScanReport {
    pub scanned: usize,
    pub added: usize,
    pub skipped_existing: usize,
    pub failed: usize,
}

pub fn scan_folder(root: &Path, conn: &Connection, app: &AppHandle) -> ScanReport {
    let mut files = Vec::new();
    let _ = walk(root, &mut files);
    let total = files.len();
    let mut report = ScanReport { scanned: 0, added: 0, skipped_existing: 0, failed: 0 };

    for f in files {
        report.scanned += 1;

        let path_str = f.to_string_lossy().into_owned();
        let exists: i64 = conn
            .query_row("SELECT COUNT(1) FROM tracks WHERE path = ?1", [&path_str], |r| r.get(0))
            .unwrap_or(0);

        if exists > 0 {
            report.skipped_existing += 1;
        } else {
            let meta = metadata::read(&f);
            let id = Uuid::new_v4().to_string();
            let res = conn.execute(
                "INSERT OR IGNORE INTO tracks
                 (id, path, title, artist, album, album_artist, track_no, disc_no, year, genre, duration_ms)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
                rusqlite::params![
                    id, path_str,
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
            if res.is_ok() { report.added += 1; } else { report.failed += 1; }
        }

        // Emit after each file. Events are tiny JSON; the frontend just keeps
        // the latest value, so per-file granularity is fine even for 1000+ files.
        let _ = app.emit(
            "library:scan-progress",
            serde_json::json!({
                "scanned": report.scanned,
                "added": report.added,
                "total": total,
            }),
        );
    }

    report
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let p = entry.path();
        if p.is_dir() {
            walk(&p, out)?;
        } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            if AUDIO_EXTS.contains(&ext.to_ascii_lowercase().as_str()) {
                out.push(p);
            }
        }
    }
    Ok(())
}

pub fn record_play(conn: &Connection, path: &Path) {
    let p = path.to_string_lossy();
    if let Ok(track_id) = conn.query_row(
        "SELECT id FROM tracks WHERE path = ?1", [p.as_ref()], |r| r.get::<_, String>(0),
    ) {
        let _ = conn.execute(
            "INSERT INTO playback_history (track_id) VALUES (?1)", [&track_id],
        );
    }
}