use serde::{Deserialize, Serialize};

/// Ordering matters: None < Line < Word < Syllable.
/// Higher sync type is better; engine only accepts a result if
/// `result.sync_type >= provider.sync_capability`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SyncType {
    None = 0,
    Line = 1,
    Word = 2,
    Syllable = 3,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricWord {
    pub start_ms: u64,
    pub end_ms: Option<u64>,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub start_ms: Option<u64>,
    pub end_ms: Option<u64>,
    pub text: String,
    pub words: Vec<LyricWord>,
    pub translation: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    pub provider_id: String,
    pub sync_type: SyncType,
    pub lines: Vec<LyricLine>,
    pub raw: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub fetched_at: i64,
}

#[derive(Clone, Debug)]
pub struct LyricsQuery {
    pub path: String,
    pub track_id: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInfo {
    pub id: String,
    pub name: String,
    pub sync_capability: SyncType,
    pub implemented: bool,
    pub enabled: bool,
    pub priority: u32,
}