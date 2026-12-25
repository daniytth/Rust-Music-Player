use crate::lyrics::lrc::parse_lrc;
use crate::lyrics::matcher::{score_candidate, MIN_CONFIDENCE};
use crate::lyrics::types::{Lyrics, LyricsQuery, SyncType};
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashMap;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
const SEARCH_URL: &str = "https://c.y.qq.com/soso/fcgi-bin/client_search_cp";
const LYRIC_URL: &str = "https://c.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg";
const REFERER: &str = "https://y.qq.com/";

#[derive(Deserialize)]
struct SearchResponse {
    data: Option<SearchData>,
}

#[derive(Deserialize)]
struct SearchData {
    song: Option<SongWrapper>,
}

#[derive(Deserialize)]
struct SongWrapper {
    list: Option<Vec<Song>>,
}

#[derive(Deserialize)]
struct Song {
    songmid: String,
    songname: String,
    singer: Option<Vec<Singer>>,
    albumname: Option<String>,
    interval: Option<u64>, // seconds
}

#[derive(Deserialize)]
struct Singer {
    name: String,
}

#[derive(Deserialize)]
struct LyricResponse {
    lyric: Option<String>,
    trans: Option<String>,
}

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

    let search_query = format!("{} {}", title, artist);
    let songs = search(&client, &search_query).await?;
    if songs.is_empty() {
        return Ok(None);
    }

    let mut scored: Vec<(u32, Song)> = songs
        .into_iter()
        .filter_map(|s| {
            let s_title = s.songname.clone();
            let s_artist = s.singer.as_ref().and_then(|x| x.first()).map(|x| x.name.clone());
            let s_album = s.albumname.clone();
            let s_duration = s.interval.map(|x| x as f64);
            let score = score_candidate(
                query,
                Some(&s_title),
                s_artist.as_deref(),
                s_album.as_deref(),
                s_duration,
            );
            if score < MIN_CONFIDENCE { None } else { Some((score, s)) }
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, song) in scored.iter().take(3) {
        if let Some(lyrics) = get_lyrics(&client, song, require_synced).await? {
            return Ok(Some(lyrics));
        }
    }

    Ok(None)
}

async fn search(client: &Client, q: &str) -> Result<Vec<Song>, String> {
    let resp = client
        .get(SEARCH_URL)
        .query(&[
            ("p", "1"),
            ("n", "20"),
            ("w", q),
            ("format", "json"),
            ("cr", "1"),
            ("new_json", "1"),
        ])
        .header("Referer", REFERER)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(Vec::new());
    }

    let data: SearchResponse = resp.json().await.map_err(|e| e.to_string())?;
    Ok(data
        .data
        .and_then(|d| d.song)
        .and_then(|s| s.list)
        .unwrap_or_default())
}

async fn get_lyrics(
    client: &Client,
    song: &Song,
    require_synced: bool,
) -> Result<Option<Lyrics>, String> {
    let resp = client
        .get(LYRIC_URL)
        .query(&[
            ("songmid", song.songmid.clone()),
            ("format", "json".to_string()),
            ("nobase64", "1".to_string()),
        ])
        .header("Referer", REFERER)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(None);
    }

    let data: LyricResponse = resp.json().await.map_err(|e| e.to_string())?;
    let Some(lrc_raw) = data.lyric.filter(|s| !s.trim().is_empty()) else {
        return Ok(None);
    };

    let parsed = parse_lrc(&lrc_raw);
    if require_synced && parsed.sync_type == SyncType::None {
        return Ok(None);
    }

    let mut lines = parsed.lines;

    // Merge translation if QQ returned one (often empty, sometimes useful).
    if let Some(trans_raw) = data.trans.filter(|s| !s.trim().is_empty()) {
        let trans = parse_lrc(&trans_raw);
        let trans_map: HashMap<u64, String> = trans
            .lines
            .into_iter()
            .filter_map(|l| l.start_ms.map(|ms| (ms, l.text)))
            .collect();
        for line in &mut lines {
            if let Some(ms) = line.start_ms {
                if let Some(t) = trans_map.get(&ms) {
                    line.translation = Some(t.clone());
                }
            }
        }
    }

    Ok(Some(Lyrics {
        provider_id: String::new(),
        sync_type: parsed.sync_type,
        lines,
        raw: lrc_raw,
        title: Some(song.songname.clone()),
        artist: song
            .singer
            .as_ref()
            .and_then(|s| s.first())
            .map(|s| s.name.clone()),
        album: song.albumname.clone(),
        duration_ms: song.interval.map(|s| s * 1000),
        fetched_at: now_unix(),
    }))
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}