use lofty::prelude::*;
use lofty::probe::Probe;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RgMode {
    Off,
    Track,
    Album,
}

impl RgMode {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "track" => RgMode::Track,
            "album" => RgMode::Album,
            _ => RgMode::Off,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            RgMode::Off => "off",
            RgMode::Track => "track",
            RgMode::Album => "album",
        }
    }
}

/// Read ReplayGain tags from a file and return the linear volume multiplier
/// to apply. Returns None if the file has no RG tags.
///
/// Handles both "-6.5 dB" and "-6.50" formats. Peak is optional — when
/// present, we clamp the gain so `peak * gain <= 1.0` (prevents clipping).
pub fn compute_gain(path: &Path, mode: RgMode) -> Option<f32> {
    if mode == RgMode::Off {
        return None;
    }

    let tagged = Probe::open(path).ok()?.read().ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;

    let (gain_str, peak_str) = match mode {
        RgMode::Track => (
            tag.get_string(&ItemKey::ReplayGainTrackGain),
            tag.get_string(&ItemKey::ReplayGainTrackPeak),
        ),
        RgMode::Album => (
            tag.get_string(&ItemKey::ReplayGainAlbumGain),
            tag.get_string(&ItemKey::ReplayGainAlbumPeak),
        ),
        RgMode::Off => return None,
    };

    let gain_db = parse_gain_db(gain_str?)?;
    let mut linear = 10.0_f32.powf(gain_db / 20.0);

    if let Some(peak_str) = peak_str {
        if let Some(peak) = parse_peak(peak_str) {
            if peak > 0.0 && linear * peak > 1.0 {
                linear = 1.0 / peak;
            }
        }
    }

    Some(linear)
}

fn parse_gain_db(s: &str) -> Option<f32> {
    let trimmed = s.trim();
    let no_unit = trimmed
        .strip_suffix("dB")
        .or_else(|| trimmed.strip_suffix("db"))
        .unwrap_or(trimmed);
    no_unit.trim().parse::<f32>().ok()
}

fn parse_peak(s: &str) -> Option<f32> {
    s.trim().parse::<f32>().ok()
}