use crate::lyrics::{engine, types::{Lyrics, ProviderInfo}};
use crate::AppState;
use tauri::State;

#[tauri::command]
pub async fn lyrics_fetch(
    path: String,
    force: Option<bool>,
    title_override: Option<String>,
    artist_override: Option<String>,
    state: State<'_, AppState>,
) -> Result<Option<Lyrics>, String> {
    let force = force.unwrap_or(false);

    if !force {
        let cached = {
            let conn = state.db.lock();
            engine::load_cached(&conn, &path)
        };
        if let Some(l) = cached {
            return Ok(Some(l));
        }
    }

    let providers = {
        let conn = state.db.lock();
        engine::load_provider_config(&conn)
    };

    let mut query = {
        let conn = state.db.lock();
        engine::query_for_path(&conn, &path)
    };
    if let Some(t) = title_override { query.title = Some(t); }
    if let Some(a) = artist_override { query.artist = Some(a); }

    let mut backend_results: std::collections::HashMap<&'static str, Option<Lyrics>> =
        std::collections::HashMap::new();

    for p in &providers {
        if !p.enabled { continue; }
        let Some(backend) = crate::lyrics::providers::backend_of(&p.id) else { continue; };

        let result = if let Some(cached_backend) = backend_results.get(backend) {
            cached_backend.clone()
        } else {
            let r = crate::lyrics::providers::fetch(&p.id, &query, p.sync_capability).await;
            let opt = match r {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("[lyrics] provider '{}' failed: {}", p.id, e);
                    None
                }
            };
            backend_results.insert(backend, opt.clone());
            opt
        };

        // No sync_type check — merged providers (like LRCLib) decide their own
        // tier internally. Whatever they return is the best they can deliver.
        if let Some(mut lyrics) = result {
            lyrics.provider_id = p.id.clone();
            {
                let conn = state.db.lock();
                let _ = engine::store_cached(&conn, &path, &lyrics);
            }
            return Ok(Some(lyrics));
        }
    }

    Ok(None)
}

#[tauri::command]
pub fn lyrics_cache_clear(state: State<'_, AppState>) -> Result<(), String> {
    let conn = state.db.lock();
    engine::clear_cache(&conn)
}

#[tauri::command]
pub fn lyrics_providers_list(state: State<'_, AppState>) -> Result<Vec<ProviderInfo>, String> {
    let conn = state.db.lock();
    Ok(engine::load_provider_config(&conn))
}

#[tauri::command]
pub fn lyrics_providers_set_enabled(
    id: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let conn = state.db.lock();
    let mut providers = engine::load_provider_config(&conn);
    if let Some(p) = providers.iter_mut().find(|p| p.id == id) {
        p.enabled = enabled;
    }
    engine::save_provider_config(&conn, &providers)
}

#[tauri::command]
pub fn lyrics_providers_reorder(
    ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let conn = state.db.lock();
    let mut providers = engine::load_provider_config(&conn);
    for (i, id) in ids.iter().enumerate() {
        if let Some(p) = providers.iter_mut().find(|p| &p.id == id) {
            p.priority = i as u32;
        }
    }
    providers.sort_by_key(|p| p.priority);
    engine::save_provider_config(&conn, &providers)
}

#[tauri::command]
pub fn lyrics_providers_reset(state: State<'_, AppState>) -> Result<Vec<ProviderInfo>, String> {
    let conn = state.db.lock();
    let defaults = crate::lyrics::providers::catalog_defaults();
    engine::save_provider_config(&conn, &defaults)?;
    Ok(defaults)
}