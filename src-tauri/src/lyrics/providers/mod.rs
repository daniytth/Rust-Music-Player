pub mod lrclib;

use crate::lyrics::types::{Lyrics, LyricsQuery, ProviderInfo, SyncType};

/// Full provider list. LRCLib is merged into one entry that tries
/// synced-then-plain internally, so the count is 16 (was 17 in §5.2).
pub const PROVIDER_CATALOG: &[(&str, &str, &str, SyncType, bool)] = &[
    ("better-lyrics-syllable", "Better Lyrics", "better-lyrics", SyncType::Syllable, false),
    ("unison-syllable",        "Unison",        "unison",         SyncType::Syllable, false),
    ("binilyrics-syllable",    "BiniLyrics",    "binilyrics",     SyncType::Syllable, false),
    ("unison-word",            "Unison",        "unison",         SyncType::Word,     false),
    ("qqmusic-word",           "QQ Music (Portato)", "qqmusic",   SyncType::Word,     false),
    ("netease-word",           "NetEase Cloud Music", "netease",  SyncType::Word,     false),
    ("better-lyrics-line",     "Better Lyrics", "better-lyrics", SyncType::Line,     false),
    ("unison-line",            "Unison",        "unison",         SyncType::Line,     false),
    ("binilyrics-line",        "BiniLyrics",    "binilyrics",     SyncType::Line,     false),
    ("lrclib",                 "LRCLib",        "lrclib",         SyncType::Line,     true),
    ("kugou-line",             "KuGou (Legato)", "kugou",        SyncType::Line,     false),
    ("netease-line",           "NetEase Cloud Music", "netease",  SyncType::Line,     false),
    ("timed-original",         "Timed from the original", "original", SyncType::Line, false),
    ("unison-none",            "Unison",        "unison",         SyncType::None,     false),
    ("netease-none",           "NetEase Cloud Music", "netease",  SyncType::None,     false),
    ("youtubemusic-none",      "YouTube Music", "ytmusic",        SyncType::None,     false),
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
    match backend_of(provider_id) {
        Some("lrclib") => {
            let mut result = lrclib::fetch(query).await?;
            if let Some(ref mut l) = result {
                l.provider_id = provider_id.to_string();
            }
            Ok(result)
        }
        Some(other) => Err(format!(
            "provider backend '{}' is not implemented — see §5.6: only documented, \
             publicly permitted APIs are wired up. Verify the API documentation and \
             terms of service before enabling this provider.",
            other
        )),
        None => Err(format!("unknown provider '{}'", provider_id)),
    }
}