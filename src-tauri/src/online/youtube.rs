use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub thumbnail_url: Option<String>,
    pub channel_title: Option<String>,
    pub source_url: String,
}

#[derive(Deserialize)]
struct SearchListResponse {
    items: Option<Vec<SearchItem>>,
}

#[derive(Deserialize)]
struct SearchItem {
    id: Option<SearchId>,
    snippet: Option<SearchSnippet>,
}

#[derive(Deserialize)]
struct SearchId {
    #[serde(rename = "videoId")]
    video_id: Option<String>,
    #[serde(rename = "channelId")]
    channel_id: Option<String>,
    #[serde(rename = "playlistId")]
    playlist_id: Option<String>,
}

#[derive(Deserialize)]
struct SearchSnippet {
    title: Option<String>,
    #[serde(rename = "channelTitle")]
    channel_title: Option<String>,
    thumbnails: Option<Thumbnails>,
}

#[derive(Deserialize)]
struct Thumbnails {
    #[serde(rename = "default")]
    default: Option<Thumbnail>,
    medium: Option<Thumbnail>,
    high: Option<Thumbnail>,
}

#[derive(Deserialize)]
struct Thumbnail {
    url: Option<String>,
}

pub async fn search(
    api_key: &str,
    query: &str,
    kind: &str,
) -> Result<Vec<SearchResult>, String> {
    if !matches!(kind, "video" | "channel" | "playlist") {
        return Err(format!("invalid search kind '{}'", kind));
    }
    let client = Client::builder()
        .user_agent("DesktopMusicPlayer/0.4.0")
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get("https://www.googleapis.com/youtube/v3/search")
        .query(&[
            ("part", "snippet"),
            ("q", query),
            ("type", kind),
            ("maxResults", "25"),
            ("key", api_key),
        ])
        .send()
        .await
        .map_err(|e| format!("request failed: {}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let msg = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("error")?.get("message")?.as_str().map(String::from))
            .unwrap_or_else(|| body.chars().take(200).collect());
        return Err(format!("YouTube API error ({}): {}", status, msg));
    }

    let data: SearchListResponse = resp.json().await.map_err(|e| e.to_string())?;
    let mut results = Vec::new();

    for item in data.items.unwrap_or_default() {
        let Some(id_obj) = item.id else { continue };
        let Some(snip) = item.snippet else { continue };

        let (id, source_url, kind_out) = match kind {
            "video" => {
                let Some(v) = id_obj.video_id else { continue };
                let url = format!("https://www.youtube.com/watch?v={}", v);
                (v, url, "video")
            }
            "channel" => {
                let Some(c) = id_obj.channel_id else { continue };
                let url = format!("https://www.youtube.com/channel/{}", c);
                (c, url, "channel")
            }
            "playlist" => {
                let Some(p) = id_obj.playlist_id else { continue };
                let url = format!("https://www.youtube.com/playlist?list={}", p);
                (p, url, "playlist")
            }
            _ => continue,
        };

        let thumb = snip
            .thumbnails
            .as_ref()
            .and_then(|t| t.high.as_ref().or(t.medium.as_ref()).or(t.default.as_ref()))
            .and_then(|t| t.url.clone());

        results.push(SearchResult {
            id,
            kind: kind_out.to_string(),
            title: snip.title.unwrap_or_default(),
            thumbnail_url: thumb,
            channel_title: snip.channel_title,
            source_url,
        });
    }

    Ok(results)
}