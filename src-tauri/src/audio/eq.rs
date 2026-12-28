use biquad::{Biquad, Coefficients, DirectForm2Transposed, Hertz, ToHertz, Type};
use serde::{Deserialize, Serialize};
use rodio::Source;

use super::pipeline::BoxedSource;

pub const NUM_BANDS: usize = 10;
pub const BAND_FREQS: [f32; NUM_BANDS] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Q for one-octave spaced bands. Standard "graphic EQ" smoothness.
const Q: f32 = 1.41;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct EqState {
    pub enabled: bool,
    /// Preset id (see `PRESET_DATA`) or the literal string "custom".
    pub preset: String,
    /// Effective gains in dB. When `preset != "custom"` these mirror the preset
    /// table; when `preset == "custom"` these are user-edited.
    pub gains: [f32; NUM_BANDS],
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct EqPreset {
    pub id: String,
    pub name: String,
    pub gains: [f32; NUM_BANDS],
}

const PRESET_DATA: &[(&str, &str, [f32; NUM_BANDS])] = &[
    ("flat",       "Flat",         [0.0; 10]),
    ("rock",       "Rock",         [4.0,  3.0,  2.0,  0.0, -1.0, -1.0,  1.0,  3.0,  4.0,  4.0]),
    ("pop",        "Pop",          [-1.0, -1.0, 0.0,  2.0,  3.0,  3.0,  2.0,  0.0, -1.0, -1.0]),
    ("jazz",       "Jazz",         [3.0,  2.0,  1.0,  2.0, -1.0, -1.0,  0.0,  1.0,  2.0,  3.0]),
    ("classical",  "Classical",    [3.0,  2.0,  1.0,  0.0,  0.0,  0.0, -1.0,  0.0,  1.0,  2.0]),
    ("bass",       "Bass Boost",   [6.0,  5.0,  4.0,  2.0,  0.0,  0.0,  0.0,  0.0,  0.0,  0.0]),
    ("vocal",      "Vocal",        [-2.0, -1.0, 0.0,  2.0,  4.0,  4.0,  3.0,  1.0,  0.0, -1.0]),
    ("electronic", "Electronic",   [5.0,  4.0,  2.0,  0.0, -2.0,  1.0,  0.0,  2.0,  4.0,  5.0]),
];

pub fn presets() -> Vec<EqPreset> {
    PRESET_DATA
        .iter()
        .map(|(id, name, gains)| EqPreset {
            id: id.to_string(),
            name: name.to_string(),
            gains: *gains,
        })
        .collect()
}

pub fn preset_gains(id: &str) -> Option<[f32; NUM_BANDS]> {
    PRESET_DATA
        .iter()
        .find(|(pid, _, _)| *pid == id)
        .map(|(_, _, gains)| *gains)
}

/// Build an EQ source that applies 10 peaking biquads in series to `inner`.
/// Per-channel state is kept separate so stereo doesn't bleed across channels.
pub fn build_eq_source(inner: BoxedSource, gains_db: [f32; NUM_BANDS]) -> EqSource {
    let channels = inner.channels() as usize;
    let sample_rate = inner.sample_rate() as f32;
    let fs: Hertz<f32> = sample_rate.hz();

    let mut bands: Vec<Vec<DirectForm2Transposed<f32>>> = Vec::with_capacity(NUM_BANDS);

    for i in 0..NUM_BANDS {
        let gain = gains_db[i].clamp(-12.0, 12.0);
        // Guard f0 < nyquist so from_params never errors on low sample rates
        let f0_hz = BAND_FREQS[i].min(sample_rate / 2.0 - 100.0).max(20.0);
        let f0 = f0_hz.hz();

        let mut per_channel = Vec::with_capacity(channels);
        for _ in 0..channels {
            let coeffs = Coefficients::<f32>::from_params(
                Type::PeakingEQ(gain),
                fs,
                f0,
                Q,
            )
            .unwrap_or_else(|_| {
                // Fallback: unity pass-through (should not happen given guard above)
                Coefficients::<f32>::from_params(
                    Type::PeakingEQ(0.0),
                    fs,
                    f0,
                    Q,
                ).expect("unity peaking coeffs")
            });
            per_channel.push(DirectForm2Transposed::<f32>::new(coeffs));
        }
        bands.push(per_channel);
    }

    EqSource {
        inner,
        bands,
        channels: channels as u16,
        current_channel: 0,
    }
}

pub struct EqSource {
    inner: BoxedSource,
    bands: Vec<Vec<DirectForm2Transposed<f32>>>,
    channels: u16,
    current_channel: u16,
}

impl Iterator for EqSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let sample = self.inner.next()?;
        let ch = self.current_channel as usize;
        let mut y = sample;
        for band in &mut self.bands {
            y = band[ch].run(y);
        }
        self.current_channel = (self.current_channel + 1) % self.channels;
        Some(y)
    }
}

impl Source for EqSource {
    fn current_frame_len(&self) -> Option<usize> { self.inner.current_frame_len() }
    fn channels(&self) -> u16 { self.inner.channels() }
    fn sample_rate(&self) -> u32 { self.inner.sample_rate() }
    fn total_duration(&self) -> Option<std::time::Duration> { self.inner.total_duration() }
    fn try_seek(&mut self, pos: std::time::Duration) -> Result<(), rodio::source::SeekError> {
        // Biquad state does not reset on seek — a few ms of transient is acceptable.
        self.inner.try_seek(pos)
    }
}