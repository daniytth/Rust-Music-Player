use crate::lyrics::lrc::parse_lrc;
use crate::lyrics::matcher::{score_candidate, MIN_CONFIDENCE};
use crate::lyrics::types::{Lyrics, LyricsQuery, SyncType};
use base64::Engine as _;
use reqwest::Client;
use serde::Deserialize;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
const SEARCH_URL: &str = "https://mobilecdn.kugou.com/api/v3/search/song";
const LYRIC_SEARCH_URL: &str = "https://krcs.kugou.com/search";
const LYRIC_DOWNLOAD_URL: &str = "https://krcs.kugou.com/download";

#[derive(Deserialize)]
struct SearchResponse {
    data: Option<SearchData>,
}

#[derive(Deserialize)]
struct SearchData {
    info: Option<Vec<Song>>,
}

#[derive(Deserialize)]
struct Song {
    filename: String,
    hash: String,
    duration: Option<u64>, // seconds
    singername: Option<String>,
    songname: Option<String>,
    album_name: Option<String>,
}

#[derive(Deserialize)]
struct LyricSearchResponse {
    candidates: Option<Vec<Candidate>>,
}

#[derive(Deserialize)]
struct Candidate {
    id: String,
    accesskey: String,
}

#[derive(Deserialize)]
struct LyricDownloadResponse {
    content: Option<String>,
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
            // KuGou sometimes leaves songname/singername empty; parse from filename
            let s_title = s
                .songname
                .clone()
                .filter(|x| !x.trim().is_empty())
                .or_else(|| s.filename.split(" - ").nth(1).map(|x| x.to_string()))
                .unwrap_or_default();
            let s_artist = s
                .singername
                .clone()
                .filter(|x| !x.trim().is_empty())
                .or_else(|| s.filename.split(" - ").next().map(|x| x.to_string()));
            let s_duration = s.duration.map(|x| x as f64);
            let score = score_candidate(
                query,
                Some(&s_title),
                s_artist.as_deref(),
                s.album_name.as_deref(),
                s_duration,
            );
            if score < MIN_CONFIDENCE { None } else { Some((score, s)) }
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0));

    for (_, song) in scored.iter().take(3) {
        if let Some(lyrics) = fetch_lyrics(&client, song, require_synced).await? {
            return Ok(Some(lyrics));
        }
    }

    Ok(None)
}

async fn search(client: &Client, q: &str) -> Result<Vec<Song>, String> {
    let resp = client
        .get(SEARCH_URL)
        .query(&[
            ("format", "json"),
            ("keyword", q),
            ("page", "1"),
            ("pagesize", "20"),
            ("showtype", "1"),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(Vec::new());
    }

    let data: SearchResponse = resp.json().await.map_err(|e| e.to_string())?;
    Ok(data.data.and_then(|d| d.info).unwrap_or_default())
}

async fn fetch_lyrics(
    client: &Client,
    song: &Song,
    require_synced: bool,
) -> Result<Option<Lyrics>, String> {
    let title = song
        .songname
        .clone()
        .filter(|x| !x.trim().is_empty())
        .or_else(|| song.filename.split(" - ").nth(1).map(|x| x.to_string()))
        .unwrap_or_default();
    let artist = song
        .singername
        .clone()
        .filter(|x| !x.trim().is_empty())
        .or_else(|| song.filename.split(" - ").next().map(|x| x.to_string()))
        .unwrap_or_default();
    let keyword = format!("{} - {}", artist, title);

    // Step 1: find candidates
    let resp = client
        .get(LYRIC_SEARCH_URL)
        .query(&[
            ("ver", "1"),
            ("man", "yes"),
            ("client", "mobi"),
            ("keyword", &keyword),
            ("duration", &song.duration.unwrap_or(0).to_string()),
            ("hash", &song.hash),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(None);
    }

    let data: LyricSearchResponse = resp.json().await.map_err(|e| e.to_string())?;
    let candidates = data.candidates.unwrap_or_default();
    if candidates.is_empty() {
        return Ok(None);
    }

    // Step 2: download from first candidate
    let candidate = &candidates[0];
    let dl_resp = client
        .get(LYRIC_DOWNLOAD_URL)
        .query(&[
            ("ver", "1"),
            ("client", "pc"),
            ("id", &candidate.id),
            ("accesskey", &candidate.accesskey),
            ("fmt", "lrc"),
            ("charset", "utf8"),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !dl_resp.status().is_success() {
        return Ok(None);
    }

    let dl_data: LyricDownloadResponse = dl_resp.json().await.map_err(|e| e.to_string())?;
    let Some(content_b64) = dl_data.content.filter(|s| !s.is_empty()) else {
        return Ok(None);
    };

    // Base64 decode
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(content_b64.trim())
        .map_err(|e| format!("kugou base64 decode: {}", e))?;
    let lrc_raw = String::from_utf8(bytes)
        .map_err(|e| format!("kugou utf8 decode: {}", e))?;

    // Sanity check — reject obvious garbage (KRC format or empty responses).
    if lrc_raw.trim().is_empty() {
        return Ok(None);
    }
    if !lrc_raw.contains('[') && lrc_raw.matches('\n').count() < 2 {
        return Ok(None);
    }

    let parsed = parse_lrc(&lrc_raw);
    if require_synced && parsed.sync_type == SyncType::None {
        return Ok(None);
    }

    Ok(Some(Lyrics {
        provider_id: String::new(),
        sync_type: parsed.sync_type,
        lines: parsed.lines,
        raw: lrc_raw,
        title: song.songname.clone(),
        artist: song.singername.clone(),
        album: song.album_name.clone(),
        duration_ms: song.duration.map(|d| d * 1000),
        fetched_at: now_unix(),
    }))
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}