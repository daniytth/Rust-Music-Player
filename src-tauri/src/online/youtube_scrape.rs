use super::youtube::SearchResult;
use reqwest::Url;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) \
    AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

/// Base64 form of YouTube's `sp` filter parameter. Decoded by YouTube into
/// a protobuf that restricts results to the given content type.
fn sp_for(kind: &str) -> Option<&'static str> {
    match kind {
        "video" => Some("EgIQAQ=="),
        "channel" => Some("EgIQAg=="),
        "playlist" => Some("EgIQAw=="),
        _ => None,
    }
}

pub async fn search(query: &str, kind: &str) -> Result<Vec<SearchResult>, String> {
    if !matches!(kind, "video" | "channel" | "playlist") {
        return Err(format!("invalid search kind '{}'", kind));
    }

    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;

    // Try with server-side type filter first.
    if let Some(sp) = sp_for(kind) {
        if let Ok(results) = try_search(&client, query, Some(sp), kind).await {
            if !results.is_empty() {
                return Ok(results);
            }
        }
    }

    // Fallback: unfiltered results, filtered client-side.
    try_search(&client, query, None, kind).await
}

async fn try_search(
    client: &reqwest::Client,
    query: &str,
    sp: Option<&str>,
    kind: &str,
) -> Result<Vec<SearchResult>, String> {
    let mut url = Url::parse("https://www.youtube.com/results")
        .map_err(|e| e.to_string())?;
    {
        let mut qp = url.query_pairs_mut();
        qp.append_pair("search_query", query);
        if let Some(sp_val) = sp {
            qp.append_pair("sp", sp_val);
        }
    }

    let html = client
        .get(url)
        .header("Accept-Language", "en-US,en;q=0.9")
        .send()
        .await
        .map_err(|e| format!("request failed: {}", e))?
        .text()
        .await
        .map_err(|e| format!("read failed: {}", e))?;

    let data = extract_yt_initial_data(&html).ok_or_else(|| {
        "could not locate ytInitialData — YouTube's page structure may have changed".to_string()
    })?;

    let results = extract_results(&data, Some(kind));

    if results.is_empty() && data.pointer("/contents/twoColumnSearchResultsRenderer").is_none() {
        return Err(
            "YouTube search results structure changed. Try adding the Data API key in Settings."
                .to_string(),
        );
    }

    Ok(results)
}

/// Find the `ytInitialData` blob and return it as parsed JSON.
fn extract_yt_initial_data(html: &str) -> Option<serde_json::Value> {
    let patterns = [
        "var ytInitialData = ",
        "window[\"ytInitialData\"] = ",
        "ytInitialData = ",
    ];
    for pat in patterns {
        if let Some(idx) = html.find(pat) {
            let start = idx + pat.len();
            if let Some(json_str) = extract_json_object(&html[start..]) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&json_str) {
                    return Some(v);
                }
            }
        }
    }
    None
}

/// Extract a brace-balanced JSON object from `s`.
fn extract_json_object(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    if bytes.first() != Some(&b'{') {
        return None;
    }
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
        } else {
            match b {
                b'"' => in_string = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(s[..=i].to_string());
                    }
                }
                _ => {}
            }
        }
    }
    None
}

fn extract_results(data: &serde_json::Value, kind_filter: Option<&str>) -> Vec<SearchResult> {
    let mut results = Vec::new();

    let Some(sections) = data
        .pointer(
            "/contents/twoColumnSearchResultsRenderer/primaryContents/sectionListRenderer/contents",
        )
        .and_then(|v| v.as_array())
    else {
        return results;
    };

    for section in sections {
        let Some(items) = section
            .pointer("/itemSectionRenderer/contents")
            .and_then(|v| v.as_array())
        else {
            continue;
        };

        for item in items {
            if kind_filter.is_none() || kind_filter == Some("video") {
                if let Some(v) = item.get("videoRenderer") {
                    if let Some(r) = parse_video(v) {
                        results.push(r);
                    }
                }
            }
            if kind_filter.is_none() || kind_filter == Some("channel") {
                if let Some(c) = item.get("channelRenderer") {
                    if let Some(r) = parse_channel(c) {
                        results.push(r);
                    }
                }
            }
            if kind_filter.is_none() || kind_filter == Some("playlist") {
                if let Some(p) = item.get("playlistRenderer") {
                    if let Some(r) = parse_playlist(p) {
                        results.push(r);
                    }
                }
            }
        }
    }

    results
}

fn parse_video(v: &serde_json::Value) -> Option<SearchResult> {
    let id = v.get("videoId")?.as_str()?.to_string();
    let title = v
        .pointer("/title/runs/0/text")
        .or_else(|| v.pointer("/title/simpleText"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let thumb = v
        .pointer("/thumbnail/thumbnails/0/url")
        .and_then(|v| v.as_str())
        .map(String::from);
    let channel = v
        .pointer("/ownerText/runs/0/text")
        .or_else(|| v.pointer("/longBylineText/runs/0/text"))
        .and_then(|v| v.as_str())
        .map(String::from);

    Some(SearchResult {
        id: id.clone(),
        kind: "video".to_string(),
        title,
        thumbnail_url: thumb,
        channel_title: channel,
        source_url: format!("https://www.youtube.com/watch?v={}", id),
    })
}

fn parse_channel(c: &serde_json::Value) -> Option<SearchResult> {
    let id = c.get("channelId")?.as_str()?.to_string();
    let title = c
        .pointer("/title/simpleText")
        .or_else(|| c.pointer("/title/runs/0/text"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let thumb = c
        .pointer("/thumbnail/thumbnails/0/url")
        .and_then(|v| v.as_str())
        .map(String::from);
    let subtitle = c
        .pointer("/subscriberCountText/simpleText")
        .or_else(|| c.pointer("/videoCountText/simpleText"))
        .and_then(|v| v.as_str())
        .map(String::from);

    Some(SearchResult {
        id: id.clone(),
        kind: "channel".to_string(),
        title,
        thumbnail_url: thumb,
        channel_title: subtitle,
        source_url: format!("https://www.youtube.com/channel/{}", id),
    })
}

fn parse_playlist(p: &serde_json::Value) -> Option<SearchResult> {
    let id = p.get("playlistId")?.as_str()?.to_string();
    let title = p
        .pointer("/title/simpleText")
        .or_else(|| p.pointer("/title/runs/0/text"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let thumb = p
        .pointer("/thumbnails/0/thumbnails/0/url")
        .or_else(|| p.pointer("/thumbnail/thumbnails/0/url"))
        .and_then(|v| v.as_str())
        .map(String::from);
    let video_count = p
        .pointer("/videoCountText/runs/0/text")
        .or_else(|| p.pointer("/videoCountText/simpleText"))
        .and_then(|v| v.as_str())
        .map(String::from);

    Some(SearchResult {
        id: id.clone(),
        kind: "playlist".to_string(),
        title,
        thumbnail_url: thumb,
        channel_title: video_count,
        source_url: format!("https://www.youtube.com/playlist?list={}", id),
    })
}