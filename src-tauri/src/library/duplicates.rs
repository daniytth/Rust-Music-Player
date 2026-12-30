use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    /// Tracks that share a fingerprint.
    pub tracks: Vec<DuplicateTrack>,
    /// Why they're grouped — e.g. "title+artist+duration" or "content hash".
    pub reason: String,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateTrack {
    pub id: String,
    pub path: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<i64>,
    pub bitrate_hint: Option<String>, // derived from extension
    /// Best-guess "keep this one" flag based on file size / format.
    pub suggested_keep: bool,
}

/// Find duplicate groups using metadata fingerprint.
/// Groups with fewer than 2 tracks are filtered out.
pub fn find_metadata_duplicates(conn: &Connection) -> Result<Vec<DuplicateGroup>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, path, title, artist, album, duration_ms
             FROM tracks
             ORDER BY path",
        )
        .map_err(|e| e.to_string())?;

    let tracks: Vec<DuplicateTrack> = stmt
        .query_map([], |r| {
            let path: String = r.get(1)?;
            let ext = std::path::Path::new(&path)
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_uppercase());
            Ok(DuplicateTrack {
                id: r.get(0)?,
                path,
                title: r.get(2)?,
                artist: r.get(3)?,
                album: r.get(4)?,
                duration_ms: r.get(5)?,
                bitrate_hint: ext,
                suggested_keep: false,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    // Group by normalized fingerprint
    let mut groups: HashMap<String, Vec<DuplicateTrack>> = HashMap::new();
    for t in tracks {
        let key = format!(
            "{}|{}|{}|{}",
            normalize(t.title.as_deref().unwrap_or("")),
            normalize(t.artist.as_deref().unwrap_or("")),
            normalize(t.album.as_deref().unwrap_or("")),
            round_duration(t.duration_ms),
        );
        groups.entry(key).or_default().push(t);
    }

    let mut out: Vec<DuplicateGroup> = groups
        .into_values()
        .filter(|g| g.len() >= 2)
        .map(|mut g| {
            // Suggest keeping the largest file (typically higher bitrate / lossless)
            let mut sizes: Vec<(usize, u64)> = g
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    let sz = std::fs::metadata(&t.path).map(|m| m.len()).unwrap_or(0);
                    (i, sz)
                })
                .collect();
            sizes.sort_by(|a, b| b.1.cmp(&a.1));
            if let Some(&(keep_idx, _)) = sizes.first() {
                g[keep_idx].suggested_keep = true;
            }

            DuplicateGroup {
                tracks: g,
                reason: "title + artist + album + duration (±3s)".to_string(),
            }
        })
        .collect();

    out.sort_by(|a, b| {
        a.tracks[0]
            .title
            .cmp(&b.tracks[0].title)
            .then_with(|| a.tracks[0].artist.cmp(&b.tracks[0].artist))
    });

    Ok(out)
}

fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn round_duration(ms: Option<i64>) -> i64 {
    // Round to nearest 3 seconds — different rips of the same track can differ slightly
    match ms {
        Some(ms) => (ms as f64 / 3000.0).round() as i64,
        None => -1,
    }
}