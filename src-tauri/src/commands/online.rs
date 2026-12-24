use crate::online::youtube::{self, SearchResult};
use crate::online::youtube_scrape;
use crate::AppState;
use tauri::State;

#[tauri::command]
pub async fn youtube_search(
    query: String,
    kind: String,
    state: State<'_, AppState>,
) -> Result<Vec<SearchResult>, String> {
    // Prefer the Data API when a key is configured.
    let api_key = {
        let conn = state.db.lock();
        conn.query_row(
            "SELECT value FROM settings WHERE key = 'youtube_api_key'",
            [],
            |r| r.get::<_, String>(0),
        )
        .ok()
        .filter(|k| !k.is_empty())
    };

    if let Some(key) = api_key {
        return youtube::search(&key, &query, &kind).await;
    }

    // No key — fall back to scraping the search results page.
    youtube_scrape::search(&query, &kind).await
}

#[tauri::command]
pub fn youtube_set_api_key(key: String, state: State<'_, AppState>) -> Result<(), String> {
    let conn = state.db.lock();
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('youtube_api_key', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [&key],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn youtube_get_api_key(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let conn = state.db.lock();
    Ok(conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'youtube_api_key'",
            [],
            |r| r.get::<_, String>(0),
        )
        .ok())
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    let parsed = reqwest::Url::parse(&url).map_err(|e| e.to_string())?;
    match parsed.scheme() {
        "http" | "https" => {}
        _ => return Err("only http/https URLs can be opened".to_string()),
    }
    open_in_browser(parsed.as_str());
    Ok(())
}

fn open_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/c", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = url;
    }
}