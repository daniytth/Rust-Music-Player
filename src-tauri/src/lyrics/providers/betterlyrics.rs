use crate::lyrics::lrc::{parse_lrc, parse_plain};
use crate::lyrics::matcher::{score_candidate, MIN_CONFIDENCE};
use crate::lyrics::types::{Lyrics, LyricsQuery, SyncType};
use reqwest::Client;
use serde_json::Value;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
const SEARCH_URL: &str = "https://lyrics.boidu.dev/api/search";

pub async fn fetch(query: &LyricsQuery) -> Result<Option<Lyrics>, String> {
    if let Some(lyrics) = fetch_with_tier(query, true).await? {
        return Ok(Some(lyrics));
    }
    fetch_with_tier(query, false).await
}

async fn fetch_with_tier(query: &LyricsQuery, require_synced: bool) -> Result<Option<Lyrics>, String> {
    let (Some(title), Some(artist)) = (query.title.as_deref(), query.artist.as_deref()) else {
        return Ok(None);
    };

    let client = Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| e.to_string())?;

    let mut params: Vec<(&str, String)> = vec![
        ("title", title.to_string()),
        ("artist", artist.to_string()),
    ];
    if let Some(a) = &query.album { params.push(("album", a.clone())); }
    if let Some(d) = query.duration_ms {
        params.push(("duration", format!("{}", (d as f64 / 1000.0).round() as i64)));
    }

    let resp = client
        .get(SEARCH_URL)
        .query(&params)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(None);
    }

    let json: Value = resp.json().await.map_err(|e| e.to_string())?;

    // The Better Lyrics API has returned both a flat shape and a nested
    // `{ data: { ... } }` shape over time. Try both.
    let node = json.get("data").unwrap_or(&json);

    let synced = node
        .get("syncedLyrics")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty());
    let plain = node
        .get("plainLyrics")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty());

    let (raw, parsed) = if let Some(s) = synced {
        let parsed = parse_lrc(s);
        if parsed.sync_type == SyncType::None {
            if require_synced { return Ok(None); }
            (s.to_string(), parse_plain(s))
        } else {
            (s.to_string(), parsed)
        }
    } else if let Some(p) = plain {
        if require_synced { return Ok(None); }
        (p.to_string(), parse_plain(p))
    } else {
        return Ok(None);
    };

    if parsed.lines.is_empty() {
        return Ok(None);
    }

    // Score the returned metadata against the query as a sanity check.
    let cand_title = node.get("title").and_then(|v| v.as_str());
    let cand_artist = node.get("artist").and_then(|v| v.as_str());
    let cand_album = node.get("album").and_then(|v| v.as_str());
    let cand_duration = node.get("duration").and_then(|v| v.as_f64());

    let confidence = score_candidate(
        query,
        cand_title.or(Some(title)),
        cand_artist.or(Some(artist)),
        cand_album,
        cand_duration,
    );
    if confidence < MIN_CONFIDENCE {
        return Ok(None);
    }

    Ok(Some(Lyrics {
        provider_id: String::new(),
        sync_type: parsed.sync_type,
        lines: parsed.lines,
        raw,
        title: cand_title.map(String::from).or_else(|| Some(title.to_string())),
        artist: cand_artist.map(String::from).or_else(|| Some(artist.to_string())),
        album: cand_album.map(String::from),
        duration_ms: cand_duration.map(|d| (d * 1000.0) as u64),
        fetched_at: now_unix(),
    }))
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}