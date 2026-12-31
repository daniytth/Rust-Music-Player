use super::DiscordConfig;
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct PlayerSnapshot {
    pub path: Option<PathBuf>,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub speed: f32,
    pub cover_url: Option<String>,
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
            duration_ms: None,
            speed: 1.0,
            cover_url: None,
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
        let start = start_ms(snapshot);
        let mut timestamps = serde_json::Map::new();
        timestamps.insert("start".into(), json!(start));
        // Start + end together make Discord draw the progress bar.
        if let Some(duration) = snapshot.duration_ms.filter(|d| *d > 0) {
            // position() is wall-clock time, so scale the length by the playback speed.
            let length = (duration as f64 / snapshot.speed as f64) as u64;
            timestamps.insert("end".into(), json!(start + length));
        }
        activity.insert("timestamps".into(), Value::Object(timestamps));
    }

    // Per-track cover first, the static asset from the settings as fallback.
    let image = snapshot
        .cover_url
        .as_deref()
        .unwrap_or(cfg.large_image_key.trim());
    if !image.is_empty() {
        let mut assets = serde_json::Map::new();
        assets.insert("large_image".into(), json!(image));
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

/// Unix time (ms) at which the current track would have started.
pub fn start_ms(snapshot: &PlayerSnapshot) -> u64 {
    unix_now_ms().saturating_sub(snapshot.position_ms)
}

fn unix_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}