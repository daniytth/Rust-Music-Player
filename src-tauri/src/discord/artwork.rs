//! Discord can't display a local file, so we need a public image URL for the cover.

use crate::online::youtube_scrape;
use reqwest::Url;
use rusqlite::Connection;
use std::time::Duration;

/// The video the app downloaded this file from, if any. Always the right cover.
pub fn downloaded_from(conn: &Connection, path: &str) -> Option<String> {
    let url: String = conn
        .query_row(
            "SELECT url FROM downloads WHERE destination = ?1 ORDER BY started_at DESC LIMIT 1",
            [path],
            |r| r.get(0),
        )
        .ok()?;
    video_id(&url).map(|id| thumbnail(&id))
}

/// Fallback: thumbnail of the first YouTube result for "artist title".
pub async fn search(artist: Option<&str>, title: &str) -> Option<String> {
    let query = format!("{} {}", artist.unwrap_or(""), title);
    let results = tokio::time::timeout(
        Duration::from_secs(5),
        youtube_scrape::search(query.trim(), "video"),
    )
    .await
    .ok()?
    .ok()?;
    results.first().map(|r| thumbnail(&r.id))
}

fn thumbnail(id: &str) -> String {
    // mqdefault is 16:9 without black bars.
    format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")
}

fn video_id(url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    let host = url.host_str()?;
    if host == "youtu.be" {
        return url.path_segments()?.next().filter(|s| !s.is_empty()).map(String::from);
    }
    if host == "youtube.com" || host.ends_with(".youtube.com") {
        return url
            .query_pairs()
            .find(|(k, _)| k == "v")
            .map(|(_, v)| v.into_owned());
    }
    None
}