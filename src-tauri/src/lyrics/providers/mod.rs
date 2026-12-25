pub mod betterlyrics;
pub mod kugou;
pub mod lrclib;
pub mod lrcred;
pub mod netease;
pub mod qqmusic;
pub mod unison;
pub mod youtubemusic;

use crate::lyrics::types::{Lyrics, LyricsQuery, ProviderInfo, SyncType};

/// One entry per backend. Each internal fetch tries synced-first, then
/// plain — the tier split from the original spec is collapsed here.
/// `sync_capability` reflects the best tier the provider can return.
/// Order is the default priority.
pub const PROVIDER_CATALOG: &[(&str, &str, &str, SyncType, bool)] = &[
    ("better-lyrics",  "Better Lyrics",         "better-lyrics", SyncType::Line,     true),
    ("unison",         "Unison",                "unison",        SyncType::Syllable, true),
    ("binilyrics",     "BiniLyrics (lrc.red)",  "binilyrics",    SyncType::Word,     true),
    ("netease",        "NetEase Cloud Music",   "netease",       SyncType::Line,     true),
    ("qqmusic",        "QQ Music",              "qqmusic",       SyncType::Line,     true),
    ("lrclib",         "LRCLib",                "lrclib",        SyncType::Line,     true),
    ("kugou",          "KuGou",                 "kugou",         SyncType::Line,     true),
    ("youtubemusic",   "YouTube Music",         "ytmusic",       SyncType::None,     true),
];

pub fn catalog_defaults() -> Vec<ProviderInfo> {
    PROVIDER_CATALOG
        .iter()
        .enumerate()
        .map(|(i, (id, name, _backend, sync_cap, implemented))| ProviderInfo {
            id: id.to_string(),
            name: name.to_string(),
            sync_capability: *sync_cap,
            implemented: *implemented,
            enabled: *implemented,
            priority: i as u32,
        })
        .collect()
}

pub fn backend_of(provider_id: &str) -> Option<&'static str> {
    PROVIDER_CATALOG
        .iter()
        .find(|(id, _, _, _, _)| *id == provider_id)
        .map(|(_, _, backend, _, _)| *backend)
}

pub fn sync_capability_of(provider_id: &str) -> Option<SyncType> {
    PROVIDER_CATALOG
        .iter()
        .find(|(id, _, _, _, _)| *id == provider_id)
        .map(|(_, _, _, cap, _)| *cap)
}

pub async fn fetch(
    provider_id: &str,
    query: &LyricsQuery,
    _sync_capability: SyncType,
) -> Result<Option<Lyrics>, String> {
    let mut result = match backend_of(provider_id) {
        Some("lrclib") => lrclib::fetch(query).await?,
        Some("netease") => netease::fetch(query).await?,
        Some("qqmusic") => qqmusic::fetch(query).await?,
        Some("kugou") => kugou::fetch(query).await?,
        Some("ytmusic") => youtubemusic::fetch(query).await?,
        Some("binilyrics") => lrcred::fetch(query).await?,
        Some("better-lyrics") => betterlyrics::fetch(query).await?,
        Some("unison") => unison::fetch(query).await?,
        Some(other) => Err(format!(
            "provider backend '{}' is not implemented — only documented, \
             publicly permitted APIs are wired up. Verify the API documentation and \
             terms of service before enabling this provider.",
            other
        ))?,
        None => Err(format!("unknown provider '{}'", provider_id))?,
    };
    if let Some(ref mut l) = result {
        l.provider_id = provider_id.to_string();
    }
    Ok(result)
}