use crate::lyrics::lrc::parse_plain;
use crate::lyrics::matcher::{score_candidate, MIN_CONFIDENCE};
use crate::lyrics::types::{Lyrics, LyricsQuery, SyncType};
use crate::online::youtube::SearchResult;
use crate::online::youtube_scrape;
use reqwest::Client;
use serde_json::Value;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
const NEXT_URL: &str = "https://music.youtube.com/youtubei/v1/next";
const CLIENT_VERSION: &str = "1.20240701.01.00";

pub async fn fetch(query: &LyricsQuery) -> Result<Option<Lyrics>, String> {
    let (Some(title), Some(artist)) = (query.title.as_deref(), query.artist.as_deref()) else {
        return Ok(None);
    };

    let client = Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| e.to_string())?;

    // Reuse the existing YouTube scraper to find candidate videos.
    let search_query = format!("{} {}", title, artist);
    let results: Vec<SearchResult> = youtube_scrape::search(&search_query, "video").await?;

    let mut scored: Vec<(u32, &SearchResult)> = results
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
        if let Some(lyrics_text) = fetch_lyrics_for_video(&client, &result.id).await? {
            let parsed = parse_plain(&lyrics_text);
            return Ok(Some(Lyrics {
                provider_id: String::new(),
                sync_type: SyncType::None,
                lines: parsed.lines,
                raw: lyrics_text,
                title: Some(result.title.clone()),
                artist: result.channel_title.clone(),
                album: None,
                duration_ms: None,
                fetched_at: now_unix(),
            }));
        }
    }

    Ok(None)
}

async fn fetch_lyrics_for_video(
    client: &Client,
    video_id: &str,
) -> Result<Option<String>, String> {
    let body = serde_json::json!({
        "context": {
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": CLIENT_VERSION,
                "hl": "en",
                "gl": "US"
            }
        },
        "videoId": video_id
    });

    let resp = client
        .post(NEXT_URL)
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(None);
    }

    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    Ok(extract_lyrics(&json))
}

fn extract_lyrics(v: &Value) -> Option<String> {
    let tabs = v
        .pointer(
            "/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs",
        )
        .and_then(|v| v.as_array())?;

    for tab in tabs {
        let title = tab
            .pointer("/tabRenderer/title")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if !title.to_lowercase().contains("lyric") {
            continue;
        }

        let shelf = tab.pointer("/tabRenderer/content/musicDescriptionShelfRenderer");

        if let Some(shelf) = shelf {
            if let Some(runs) = shelf.pointer("/description/runs").and_then(|v| v.as_array()) {
                let text: String = runs
                    .iter()
                    .filter_map(|r| r.get("text").and_then(|v| v.as_str()))
                    .collect::<Vec<_>>()
                    .join("");
                if !text.trim().is_empty() {
                    return Some(text.trim().to_string());
                }
            }
            if let Some(text) = shelf
                .pointer("/description/simpleText")
                .and_then(|v| v.as_str())
            {
                if !text.trim().is_empty() {
                    return Some(text.trim().to_string());
                }
            }
        }
    }

    None
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}