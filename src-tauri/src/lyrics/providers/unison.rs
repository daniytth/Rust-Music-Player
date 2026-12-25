use crate::lyrics::matcher::{score_candidate, MIN_CONFIDENCE};
use crate::lyrics::ttml::parse_ttml;
use crate::lyrics::types::{Lyrics, LyricsQuery, SyncType};
use crate::online::youtube_scrape;
use reqwest::Client;
use serde::Deserialize;

const USER_AGENT: &str = "DesktopMusicPlayer/1.3.1 (+https://github.com/daniytth/Rust-Music-Player)";
const API_URL: &str = "https://unison.betterlyrics.org/lyrics";

#[derive(Deserialize)]
struct UnisonResponse {
    success: Option<bool>,
    data: Option<UnisonData>,
}

#[derive(Deserialize)]
struct UnisonData {
    #[serde(rename = "videoId")]
    #[allow(dead_code)]
    video_id: Option<String>,
    lyrics: Option<String>,
    song: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    #[allow(dead_code)]
    #[serde(rename = "syncType")]
    sync_type: Option<String>,
}

pub async fn fetch(query: &LyricsQuery) -> Result<Option<Lyrics>, String> {
    // Step 1: extract video ID from file path if it's a yt-dlp download
    if let Some(video_id) = extract_video_id_from_path(&query.path) {
        if let Some(lyrics) = try_fetch_by_video_id(&video_id, query).await? {
            return Ok(Some(lyrics));
        }
    }

    // Step 2: search YouTube for the track
    let (Some(title), Some(artist)) = (query.title.as_deref(), query.artist.as_deref()) else {
        return Ok(None);
    };

    let search_query = format!("{} {}", title, artist);
    let results = match youtube_scrape::search(&search_query, "video").await {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[unison] YouTube search failed: {}", e);
            return Ok(None);
        }
    };

    let mut scored: Vec<(u32, &crate::online::youtube::SearchResult)> = results
        .iter()
        .filter_map(|r| {
            let score = score_candidate(
                query,
                Some(&r.title),
                r.channel_title.as_deref(),
                None,
                None,
            );
            if score < MIN_CONFIDENCE { None } else { Some((score, r)) }
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, result) in scored.iter().take(3) {
        if let Some(lyrics) = try_fetch_by_video_id(&result.id, query).await? {
            return Ok(Some(lyrics));
        }
    }

    Ok(None)
}

async fn try_fetch_by_video_id(
    video_id: &str,
    query: &LyricsQuery,
) -> Result<Option<Lyrics>, String> {
    let client = Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(API_URL)
        .query(&[("v", video_id)])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(None);
    }

    let data: UnisonResponse = match resp.json().await {
        Ok(d) => d,
        Err(_) => return Ok(None),
    };

    if !data.success.unwrap_or(false) {
        return Ok(None);
    }

    let Some(d) = data.data else { return Ok(None) };
    let Some(lyrics_xml) = d.lyrics.filter(|s| !s.trim().is_empty()) else {
        return Ok(None);
    };

    let parsed = parse_ttml(&lyrics_xml);
    if parsed.lines.is_empty() {
        return Ok(None);
    }

    Ok(Some(Lyrics {
        provider_id: String::new(),
        sync_type: parsed.sync_type,
        lines: parsed.lines,
        raw: lyrics_xml,
        title: d.song.or_else(|| query.title.clone()),
        artist: d.artist.or_else(|| query.artist.clone()),
        album: d.album.or_else(|| query.album.clone()),
        duration_ms: query.duration_ms.map(|ms| ms as u64),
        fetched_at: now_unix(),
    }))
}

/// Extract a YouTube video ID from the end of a yt-dlp filename, e.g.
/// `Artist - Title [dQw4w9WgXcQ].opus` → "dQw4w9WgXcQ".
fn extract_video_id_from_path(path: &str) -> Option<String> {
    let stem = std::path::Path::new(path).file_stem()?.to_str()?;
    if !stem.ends_with(']') {
        return None;
    }
    let open = stem.rfind('[')?;
    let id = &stem[open + 1..stem.len() - 1];
    if id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        Some(id.to_string())
    } else {
        None
    }
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}