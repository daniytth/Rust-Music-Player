use crate::lyrics::lrc::{parse_lrc, parse_plain};
use crate::lyrics::matcher::{score_candidate, MIN_CONFIDENCE};
use crate::lyrics::types::{Lyrics, LyricsQuery, SyncType};
use parking_lot::RwLock;
use reqwest::Client;
use serde::Deserialize;

const SEARCH_URL: &str = "https://lrc.red/search.json";
const LYRICS_URL_BASE: &str = "https://lrc.red/s";

/// lrc.red requires a User-Agent that names the app, with a URL and a
/// contact email. Users set this in Settings. If unset, we use a fallback
/// that still identifies the app but may be rate-limited.
static USER_AGENT: RwLock<Option<String>> = RwLock::new(None);

pub fn set_user_agent(ua: String) {
    *USER_AGENT.write() = Some(ua);
}

fn get_user_agent() -> String {
    USER_AGENT
        .read()
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            "DesktopMusicPlayer/1.2.0 (+https://github.com/example/desktop-music-player)"
                .to_string()
        })
}

#[derive(Deserialize)]
struct SearchResponse {
    hits: Option<Vec<Hit>>,
}

#[derive(Deserialize)]
struct Hit {
    #[serde(default)]
    isrc: Option<String>,
    title: String,
    artist: String,
    #[serde(default)]
    album: Option<String>,
    #[serde(default)]
    duration: Option<f64>, // seconds
}

pub async fn fetch(query: &LyricsQuery) -> Result<Option<Lyrics>, String> {
    let (Some(title), Some(artist)) = (query.title.as_deref(), query.artist.as_deref()) else {
        return Ok(None);
    };

    let client = Client::builder()
        .user_agent(get_user_agent())
        .build()
        .map_err(|e| e.to_string())?;

    let search_q = format!("{} {}", title, artist);
    let resp = client
        .get(SEARCH_URL)
        .query(&[("q", search_q.as_str())])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(None);
    }

    let data: SearchResponse = resp.json().await.map_err(|e| e.to_string())?;
    let hits = data.hits.unwrap_or_default();

    let mut scored: Vec<(u32, Hit)> = hits
        .into_iter()
        .filter(|h| {
            h.isrc
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
        })
        .filter_map(|h| {
            let score = score_candidate(
                query,
                Some(&h.title),
                Some(&h.artist),
                h.album.as_deref(),
                h.duration,
            );
            if score < MIN_CONFIDENCE { None } else { Some((score, h)) }
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, hit) in scored.iter().take(3) {
        let Some(isrc) = hit.isrc.as_deref() else { continue };
        let url = format!("{}/{}.lrc", LYRICS_URL_BASE, isrc);

        let lrc_resp = match client.get(&url).send().await {
            Ok(r) => r,
            Err(_) => continue,
        };
        if !lrc_resp.status().is_success() {
            continue;
        }
        let lrc_raw = match lrc_resp.text().await {
            Ok(t) => t,
            Err(_) => continue,
        };
        if lrc_raw.trim().is_empty() {
            continue;
        }

        let parsed = parse_lrc(&lrc_raw);
        if parsed.lines.is_empty() {
            // Fall back to plain-text parse (rare — lrc.red always returns
            // LRC format, but the defensive check costs nothing)
            let plain = parse_plain(&lrc_raw);
            if plain.lines.is_empty() {
                continue;
            }
            return Ok(Some(Lyrics {
                provider_id: String::new(),
                sync_type: plain.sync_type,
                lines: plain.lines,
                raw: lrc_raw,
                title: Some(hit.title.clone()),
                artist: Some(hit.artist.clone()),
                album: hit.album.clone(),
                duration_ms: hit.duration.map(|d| (d * 1000.0) as u64),
                fetched_at: now_unix(),
            }));
        }

        return Ok(Some(Lyrics {
            provider_id: String::new(),
            sync_type: parsed.sync_type,
            lines: parsed.lines,
            raw: lrc_raw,
            title: Some(hit.title.clone()),
            artist: Some(hit.artist.clone()),
            album: hit.album.clone(),
            duration_ms: hit.duration.map(|d| (d * 1000.0) as u64),
            fetched_at: now_unix(),
        }));
    }

    Ok(None)
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}