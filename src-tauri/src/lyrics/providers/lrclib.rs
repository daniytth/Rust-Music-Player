use crate::lyrics::lrc::{parse_lrc, parse_plain};
use crate::lyrics::matcher::{score_candidate, MIN_CONFIDENCE};
use crate::lyrics::types::{Lyrics, LyricsQuery, SyncType};
use reqwest::Client;
use serde::Deserialize;

const USER_AGENT: &str = "DesktopMusicPlayer/0.6.0 (Tauri; +https://github.com/example/desktop-music-player)";
const API_BASE: &str = "https://lrclib.net/api";

#[derive(Deserialize)]
struct LrclibResponse {
    #[serde(rename = "trackName")]
    track_name: String,
    #[serde(rename = "artistName")]
    artist_name: String,
    #[serde(rename = "albumName")]
    album_name: Option<String>,
    duration: Option<f64>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
}

/// Merged LRCLib fetch: try synced first, fall back to plain.
pub async fn fetch(query: &LyricsQuery) -> Result<Option<Lyrics>, String> {
    if let Some(lyrics) = fetch_with_tier(query, true).await? {
        return Ok(Some(lyrics));
    }
    fetch_with_tier(query, false).await
}

async fn fetch_with_tier(query: &LyricsQuery, require_synced: bool) -> Result<Option<Lyrics>, String> {
    if query.title.is_none() || query.artist.is_none() {
        return Ok(None);
    }
    let client = Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| e.to_string())?;

    if let Some(data) = call_get(&client, query).await? {
        if let Some(lyrics) = convert(data, query, require_synced) {
            return Ok(Some(lyrics));
        }
    }

    let results = call_search(&client, query).await?;
    let mut best: Option<(u32, LrclibResponse)> = None;
    for r in results {
        let score = score_candidate(
            query,
            Some(&r.track_name),
            Some(&r.artist_name),
            r.album_name.as_deref(),
            r.duration,
        );
        if score < MIN_CONFIDENCE { continue; }
        let is_synced = r.synced_lyrics.is_some();
        if require_synced && !is_synced { continue; }
        match &best {
            Some((bs, _)) if *bs >= score => {}
            _ => best = Some((score, r)),
        }
    }
    Ok(best.and_then(|(_, r)| convert(r, query, require_synced)))
}

async fn call_get(client: &Client, q: &LyricsQuery) -> Result<Option<LrclibResponse>, String> {
    let title = q.title.as_deref().ok_or("no title")?;
    let artist = q.artist.as_deref().ok_or("no artist")?;

    let mut params: Vec<(&str, String)> = vec![
        ("track_name", title.to_string()),
        ("artist_name", artist.to_string()),
    ];
    if let Some(a) = &q.album { params.push(("album_name", a.clone())); }
    if let Some(d) = q.duration_ms {
        params.push(("duration", format!("{}", (d as f64 / 1000.0).round() as i64)));
    }

    let resp = client
        .get(format!("{}/get", API_BASE))
        .query(&params)
        .header("User-Agent", USER_AGENT)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if resp.status().is_success() {
        let data: LrclibResponse = resp.json().await.map_err(|e| e.to_string())?;
        return Ok(Some(data));
    }
    Ok(None)
}

async fn call_search(client: &Client, q: &LyricsQuery) -> Result<Vec<LrclibResponse>, String> {
    let title = q.title.as_deref().ok_or("no title")?;
    let artist = q.artist.as_deref().ok_or("no artist")?;

    let params = vec![
        ("track_name", title.to_string()),
        ("artist_name", artist.to_string()),
    ];

    let resp = client
        .get(format!("{}/search", API_BASE))
        .query(&params)
        .header("User-Agent", USER_AGENT)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(Vec::new());
    }
    resp.json().await.map_err(|e| e.to_string())
}

fn convert(resp: LrclibResponse, query: &LyricsQuery, require_synced: bool) -> Option<Lyrics> {
    let (raw, parsed) = if let Some(s) = resp.synced_lyrics.clone() {
        let parsed = parse_lrc(&s);
        if parsed.sync_type == SyncType::None {
            if require_synced { return None; }
            let plain = parse_plain(&s);
            (s, plain)
        } else {
            (s, parsed)
        }
    } else if let Some(p) = resp.plain_lyrics.clone() {
        if require_synced { return None; }
        let plain = parse_plain(&p);
        (p, plain)
    } else {
        return None;
    };

    let confidence = score_candidate(
        query,
        Some(&resp.track_name),
        Some(&resp.artist_name),
        resp.album_name.as_deref(),
        resp.duration,
    );
    if confidence < MIN_CONFIDENCE { return None; }

    Some(Lyrics {
        provider_id: String::new(),
        sync_type: parsed.sync_type,
        lines: parsed.lines,
        raw,
        title: Some(resp.track_name),
        artist: Some(resp.artist_name),
        album: resp.album_name,
        duration_ms: resp.duration.map(|d| (d * 1000.0) as u64),
        fetched_at: now_unix(),
    })
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}