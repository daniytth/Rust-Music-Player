use super::DiscordConfig;
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct PlayerSnapshot {
    pub path: Option<PathBuf>,
    pub playing: bool,
    pub position_ms: u64,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
}

impl PlayerSnapshot {
    pub fn stopped() -> Self {
        Self {
            path: None,
            playing: false,
            position_ms: 0,
            title: None,
            artist: None,
            album: None,
        }
    }
}

pub fn build_activity(snapshot: &PlayerSnapshot, cfg: &DiscordConfig) -> Option<Value> {
    let Some(path) = &snapshot.path else {
        return None;
    };

    if cfg.hide_when_paused && !snapshot.playing {
        return None;
    }

    let mut activity = serde_json::Map::new();
    activity.insert("type".into(), json!(2)); // Listening

    if cfg.show_title {
        let title = snapshot
            .title
            .clone()
            .or_else(|| filename(&path.to_string_lossy()))
            .unwrap_or_else(|| "Unknown".to_string());
        activity.insert("details".into(), json!(title));
    }

    let state_text = if !snapshot.playing {
        "Paused".to_string()
    } else if cfg.show_artist {
        snapshot
            .artist
            .clone()
            .unwrap_or_else(|| "Playing".to_string())
    } else {
        "Playing".to_string()
    };
    activity.insert("state".into(), json!(state_text));

    if cfg.show_elapsed && snapshot.playing {
        let now = unix_now();
        let start = now.saturating_sub(snapshot.position_ms / 1000);
        activity.insert("timestamps".into(), json!({ "start": start }));
    }

    if !cfg.large_image_key.trim().is_empty() {
        let mut assets = serde_json::Map::new();
        assets.insert("large_image".into(), json!(cfg.large_image_key));
        if cfg.show_album {
            if let Some(album) = &snapshot.album {
                assets.insert("large_text".into(), json!(album));
            }
        }
        activity.insert("assets".into(), Value::Object(assets));
    }

    Some(Value::Object(activity))
}

fn filename(path: &str) -> Option<String> {
    std::path::Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}