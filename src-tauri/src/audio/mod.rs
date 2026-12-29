use cpal::traits::{DeviceTrait, HostTrait};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use serde::Serialize;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::time::Duration;
use thiserror::Error;

mod crossfade;
pub mod eq;
mod pipeline;
mod replaygain;
pub mod sleep_timer;
mod visualizer;

use crossfade::CrossfadeSession;
use pipeline::{build_source, BoxedSource, SourceOpts};
pub use replaygain::RgMode;
pub use visualizer::VisualizerTap;

pub const fn eq_num_bands() -> usize { eq::NUM_BANDS }
pub fn eq_preset_gains(id: &str) -> Option<[f32; eq::NUM_BANDS]> { eq::preset_gains(id) }

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("output device unavailable: {0}")] Device(String),
    #[error("decode failed: {0}")] Decode(String),
    #[error("no track loaded")] NoTrack,
    #[error("seek not supported")] SeekUnsupported,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode { Off, All, One }

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevice {
    pub name: String,
    pub display_name: String,
    pub is_default: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackOptions {
    pub speed: f32,
    pub replaygain_mode: RgMode,
    pub crossfade_secs: f32,
    pub fade_skip_on_transcode: bool,
}

pub fn list_output_devices() -> Vec<AudioDevice> {
    let host = cpal::default_host();
    let default_name = host.default_output_device().and_then(|d| d.name().ok());

    let mut devices = Vec::new();
    devices.push(AudioDevice {
        name: String::new(),
        display_name: match &default_name {
            Some(n) => format!("System default ({})", n),
            None => "System default".to_string(),
        },
        is_default: true,
    });

    if let Ok(iter) = host.output_devices() {
        for device in iter {
            if let Ok(name) = device.name() {
                let is_os_default = default_name.as_deref() == Some(name.as_str());
                devices.push(AudioDevice {
                    name: name.clone(),
                    display_name: if is_os_default {
                        format!("{} (OS default)", name)
                    } else {
                        name
                    },
                    is_default: false,
                });
            }
        }
    }

    devices
}

struct StreamGuard {
    _shutdown: Sender<()>,
}

struct ActiveSink {
    sink: Sink,
    base_volume: f32,
    path: PathBuf,
    is_primary: bool,
    duration_ms: Option<u64>,
}

pub struct AudioEngine {
    sink_a: Option<ActiveSink>,
    sink_b: Option<ActiveSink>,
    crossfade: Option<CrossfadeSession>,

    handle: OutputStreamHandle,
    queue: Vec<PathBuf>,
    index: usize,
    volume: f32,
    shuffle: bool,
    repeat: RepeatMode,
    loaded_path: Option<PathBuf>,
    transcoded_path: Option<PathBuf>,
    preloaded_path: Option<PathBuf>,

    speed: f32,
    replaygain_mode: RgMode,
    eq_gains: Option<[f32; eq::NUM_BANDS]>,
    visualizer: VisualizerTap,

    crossfade_secs: f32,
    fade_skip_on_transcode: bool,

    current_duration_ms: Option<u64>,
    next_duration_ms: Option<u64>,

    _stream_guard: StreamGuard,
}

fn spawn_stream_for_device(
    device_name: Option<&str>,
) -> Result<(OutputStreamHandle, StreamGuard, Option<String>), AudioError> {
    let (handle_tx, handle_rx) = mpsc::channel::<Result<(OutputStreamHandle, Option<String>), String>>();
    let (shutdown_tx, shutdown_rx) = mpsc::channel::<()>();
    let device_name_owned = device_name.map(String::from);

    std::thread::spawn(move || {
        let result: Result<(OutputStream, OutputStreamHandle, Option<String>), String> =
            match device_name_owned {
                None => OutputStream::try_default()
                    .map(|(s, h)| (s, h, None))
                    .map_err(|e| e.to_string()),
                Some(name) => {
                    let host = cpal::default_host();
                    let device = host.output_devices().ok().and_then(|iter| {
                        iter.into_iter()
                            .find(|d| d.name().ok().as_deref() == Some(name.as_str()))
                    });

                    match device {
                        Some(d) => match OutputStream::try_from_device(&d) {
                            Ok((s, h)) => Ok((s, h, Some(name.clone()))),
                            Err(e) => {
                                eprintln!("[audio] failed to open '{}': {}, using system default", name, e);
                                OutputStream::try_default()
                                    .map(|(s, h)| (s, h, None))
                                    .map_err(|e2| e2.to_string())
                            }
                        },
                        None => {
                            eprintln!("[audio] device '{}' not found, using system default", name);
                            OutputStream::try_default()
                                .map(|(s, h)| (s, h, None))
                                .map_err(|e| e.to_string())
                        }
                    }
                }
            };

        match result {
            Ok((stream, handle, actual)) => {
                if handle_tx.send(Ok((handle, actual))).is_err() { return; }
                let _ = shutdown_rx.recv();
                drop(stream);
            }
            Err(e) => { let _ = handle_tx.send(Err(e)); }
        }
    });

    let (handle, actual) = handle_rx
        .recv()
        .map_err(|e| AudioError::Device(e.to_string()))?
        .map_err(AudioError::Device)?;

    Ok((handle, StreamGuard { _shutdown: shutdown_tx }, actual))
}

impl AudioEngine {
    pub fn new() -> Result<Self, AudioError> {
        Self::with_device(None)
    }

    pub fn with_device(device_name: Option<&str>) -> Result<Self, AudioError> {
        let (handle, guard, _actual) = spawn_stream_for_device(device_name)?;
        Ok(Self {
            sink_a: None,
            sink_b: None,
            crossfade: None,
            handle,
            queue: Vec::new(),
            index: 0,
            volume: 1.0,
            shuffle: false,
            repeat: RepeatMode::Off,
            loaded_path: None,
            transcoded_path: None,
            preloaded_path: None,
            speed: 1.0,
            replaygain_mode: RgMode::Off,
            eq_gains: None,
            visualizer: VisualizerTap::new(),
            crossfade_secs: 0.0,
            fade_skip_on_transcode: true,
            current_duration_ms: None,
            next_duration_ms: None,
            _stream_guard: guard,
        })
    }

    pub fn visualizer(&self) -> VisualizerTap {
        self.visualizer.clone()
    }

    pub fn change_device(&mut self, device_name: Option<String>) -> Result<Option<String>, AudioError> {
        let current_path = self.loaded_path.clone();
        let current_position = self.position();
        let was_playing = self.is_playing();

        self.stop();

        let (handle, guard, actual) = spawn_stream_for_device(device_name.as_deref())?;
        self.handle = handle;
        self._stream_guard = guard;

        if let Some(path) = current_path {
            if self.play_path(&path).is_ok() {
                if !was_playing {
                    if let Some(a) = &self.sink_a { a.sink.pause(); }
                }
                if (self.speed - 1.0).abs() < 0.001 {
                    let _ = self.seek(current_position);
                }
            }
        }

        Ok(actual)
    }

    pub fn set_queue(&mut self, queue: Vec<PathBuf>, index: usize) {
        self.queue = queue;
        self.index = index.min(self.queue.len().saturating_sub(1));
        self.preloaded_path = None;
    }

    // ---- Options ----

    pub fn speed(&self) -> f32 { self.speed }
    pub fn replaygain_mode(&self) -> RgMode { self.replaygain_mode }
    pub fn eq_gains(&self) -> Option<[f32; eq::NUM_BANDS]> { self.eq_gains }
    pub fn crossfade_secs(&self) -> f32 { self.crossfade_secs }
    pub fn fade_skip_on_transcode(&self) -> bool { self.fade_skip_on_transcode }

    pub fn options(&self) -> PlaybackOptions {
        PlaybackOptions {
            speed: self.speed,
            replaygain_mode: self.replaygain_mode,
            crossfade_secs: self.crossfade_secs,
            fade_skip_on_transcode: self.fade_skip_on_transcode,
        }
    }

    pub fn set_speed(&mut self, speed: f32) -> Result<(), AudioError> {
        let speed = speed.clamp(0.5, 2.0);
        if (speed - self.speed).abs() < 0.001 { return Ok(()); }
        self.speed = speed;
        self.rebuild_if_loaded()
    }

    pub fn set_replaygain_mode(&mut self, mode: RgMode) -> Result<(), AudioError> {
        if mode == self.replaygain_mode { return Ok(()); }
        self.replaygain_mode = mode;
        self.rebuild_if_loaded()
    }

    pub fn set_eq(&mut self, gains: Option<[f32; eq::NUM_BANDS]>) -> Result<(), AudioError> {
        self.eq_gains = gains;
        self.rebuild_if_loaded()
    }

    pub fn set_crossfade_secs(&mut self, secs: f32) {
        self.crossfade_secs = secs.clamp(0.0, 12.0);
    }

    pub fn set_fade_skip_on_transcode(&mut self, on: bool) {
        self.fade_skip_on_transcode = on;
    }

    pub fn set_current_duration_ms(&mut self, ms: Option<u64>) {
        self.current_duration_ms = ms;
        if let Some(a) = &mut self.sink_a {
            a.duration_ms = ms;
        }
    }

    pub fn set_next_duration_ms(&mut self, ms: Option<u64>) {
        self.next_duration_ms = ms;
    }

    fn rebuild_if_loaded(&mut self) -> Result<(), AudioError> {
        if self.crossfade.is_some() {
            self.finish_crossfade();
        }
        if let Some(path) = self.loaded_path.clone() {
            let was_playing = self.is_playing();
            let pos = self.position();
            self.rebuild_at_position(&path, pos, was_playing)?;
        }
        Ok(())
    }

    fn rebuild_at_position(
        &mut self,
        path: &Path,
        pos: Duration,
        play_after: bool,
    ) -> Result<(), AudioError> {
        self.stop_primary();
        let source = self.build_source_for_path(path)?;
        let sink = Sink::try_new(&self.handle)
            .map_err(|e| AudioError::Device(e.to_string()))?;
        sink.set_volume(self.volume);
        sink.append(BoxedSource::new(source));
        if (self.speed - 1.0).abs() < 0.001 {
            let _ = sink.try_seek(pos);
        }
        if play_after { sink.play(); } else { sink.pause(); }
        self.sink_a = Some(ActiveSink {
            sink,
            base_volume: self.volume,
            path: path.to_path_buf(),
            is_primary: true,
            duration_ms: self.current_duration_ms,
        });
        self.loaded_path = Some(path.to_path_buf());
        Ok(())
    }

    // ---- Playback ----

    pub fn play_path(&mut self, path: &Path) -> Result<(), AudioError> {
        self.stop();
        self.loaded_path = None;
        let source = self.build_source_for_path(path)?;
        let sink = Sink::try_new(&self.handle)
            .map_err(|e| AudioError::Device(e.to_string()))?;
        sink.set_volume(self.volume);
        sink.append(BoxedSource::new(source));
        sink.play();
        self.sink_a = Some(ActiveSink {
            sink,
            base_volume: self.volume,
            path: path.to_path_buf(),
            is_primary: true,
            duration_ms: self.current_duration_ms,
        });
        self.loaded_path = Some(path.to_path_buf());
        self.preloaded_path = None;
        Ok(())
    }

    fn build_source_for_path(
        &mut self,
        path: &Path,
    ) -> Result<Box<dyn Source<Item = f32> + Send>, AudioError> {
        let base = self.decode_to_source(path)?;
        let replaygain_gain = replaygain::compute_gain(path, self.replaygain_mode);
        let opts = SourceOpts {
            speed: self.speed,
            replaygain_gain,
            eq_gains: self.eq_gains,
            visualizer: Some(self.visualizer.clone()),
        };
        Ok(build_source(base, &opts))
    }

    fn decode_to_source(
        &mut self,
        path: &Path,
    ) -> Result<Box<dyn Source<Item = f32> + Send>, AudioError> {
        match self.try_decode_direct(path) {
            Ok(src) => Ok(src),
            Err(direct_err) => {
                match self.try_decode_via_ffmpeg(path) {
                    Ok(src) => Ok(src),
                    Err(fallback_err) => Err(AudioError::Decode(format!(
                        "direct: {direct_err}; ffmpeg fallback: {fallback_err}"
                    ))),
                }
            }
        }
    }

    fn try_decode_direct(
        &self,
        path: &Path,
    ) -> Result<Box<dyn Source<Item = f32> + Send>, AudioError> {
        let file = File::open(path).map_err(|e| {
            AudioError::Decode(format!("{} ({})", path.display(), e))
        })?;
        let reader = BufReader::new(file);

        let decoder_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            Decoder::new(reader)
        }));

        let decoder = match decoder_result {
            Ok(Ok(d)) => d,
            Ok(Err(e)) => {
                return Err(AudioError::Decode(format!("{} ({})", path.display(), e)));
            }
            Err(_) => {
                return Err(AudioError::Decode(format!(
                    "{} (decoder panicked — file may be corrupt)",
                    path.display()
                )));
            }
        };

        let source = decoder.convert_samples::<f32>();
        Ok(Box::new(source))
    }

    fn try_decode_via_ffmpeg(
        &mut self,
        path: &Path,
    ) -> Result<Box<dyn Source<Item = f32> + Send>, AudioError> {
        let ffmpeg = find_ffmpeg().ok_or_else(|| {
            AudioError::Decode("ffmpeg not available for fallback transcode".to_string())
        })?;

        let cache_dir = transcode_cache_dir()?;
        std::fs::create_dir_all(&cache_dir).map_err(|e| {
            AudioError::Decode(format!("cache dir creation failed: {}", e))
        })?;

        let meta = std::fs::metadata(path).map_err(|e| {
            AudioError::Decode(format!("metadata: {}", e))
        })?;
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let key = fnv1a_hex(&format!("{}|{}|{}", path.display(), meta.len(), mtime));
        let temp_path = cache_dir.join(format!("{}.wav", key));

        if !temp_path.exists() {
            let part_path = cache_dir.join(format!("{}.part", key));

            let mut cmd = Command::new(&ffmpeg);
            cmd.args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y"])
                .arg("-i")
                .arg(path)
                .args(["-map", "0:a:0", "-vn", "-c:a", "pcm_s16le", "-f", "wav"])
                .arg(&part_path)
                .stdin(Stdio::null());

            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000);
            }

            let output = cmd
                .output()
                .map_err(|e| AudioError::Decode(format!("ffmpeg spawn: {}", e)))?;

            if !output.status.success() {
                let _ = std::fs::remove_file(&part_path);
                return Err(AudioError::Decode(format!(
                    "ffmpeg transcode failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                )));
            }

            std::fs::rename(&part_path, &temp_path)
                .map_err(|e| AudioError::Decode(format!("cache rename: {}", e)))?;
        }

        self.transcoded_path = Some(temp_path.clone());
        let source = self.try_decode_direct(&temp_path)?;
        Ok(source)
    }

    pub fn toggle_pause(&mut self) {
        if self.crossfade.is_some() {
            if let Some(a) = &self.sink_a {
                if a.sink.is_paused() { a.sink.play(); } else { a.sink.pause(); }
            }
            if let Some(b) = &self.sink_b {
                if b.sink.is_paused() { b.sink.play(); } else { b.sink.pause(); }
            }
            return;
        }

        match &self.sink_a {
            Some(a) => {
                if a.sink.is_paused() { a.sink.play(); } else { a.sink.pause(); }
            }
            None => {
                if let Some(path) = self.loaded_path.clone() {
                    let _ = self.play_path(&path);
                }
            }
        }
    }

    pub fn pause(&mut self) {
        if let Some(a) = &self.sink_a {
            if !a.sink.is_paused() { a.sink.pause(); }
        }
        if let Some(b) = &self.sink_b {
            if !b.sink.is_paused() { b.sink.pause(); }
        }
    }

    pub fn stop(&mut self) {
        self.stop_primary();
        self.stop_secondary();
        self.crossfade = None;
        self.transcoded_path = None;
        self.preloaded_path = None;
        self.visualizer.clear();
    }

    fn stop_primary(&mut self) {
        if let Some(a) = self.sink_a.take() { a.sink.stop(); }
    }

    fn stop_secondary(&mut self) {
        if let Some(b) = self.sink_b.take() { b.sink.stop(); }
        self.preloaded_path = None;
    }

    pub fn seek(&mut self, pos: Duration) -> Result<(), AudioError> {
        if self.crossfade.is_some() {
            self.finish_crossfade();
        }

        let Some(a) = &self.sink_a else { return Err(AudioError::NoTrack); };

        if (self.speed - 1.0).abs() < 0.001 {
            a.sink.try_seek(pos).map_err(|_| AudioError::SeekUnsupported)
        } else {
            let path = self.loaded_path.clone().ok_or(AudioError::NoTrack)?;
            let was_playing = self.is_playing();
            self.rebuild_at_position(&path, pos, was_playing)
        }
    }

    pub fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 1.5);
        if self.crossfade.is_none() {
            if let Some(a) = &mut self.sink_a {
                a.base_volume = self.volume;
                a.sink.set_volume(self.volume);
            }
        }
    }

    pub fn set_shuffle(&mut self, on: bool) { self.shuffle = on; }
    pub fn set_repeat(&mut self, mode: RepeatMode) { self.repeat = mode; }

    pub fn position(&self) -> Duration {
        if let Some(a) = &self.sink_a {
            if a.is_primary {
                return a.sink.get_pos();
            }
        }
        if let Some(b) = &self.sink_b {
            return b.sink.get_pos();
        }
        Duration::ZERO
    }

    pub fn is_playing(&self) -> bool {
        let a = self.sink_a.as_ref()
            .map(|s| !s.sink.is_paused() && !s.sink.empty()).unwrap_or(false);
        let b = self.sink_b.as_ref()
            .map(|s| !s.sink.is_paused() && !s.sink.empty()).unwrap_or(false);
        a || b
    }

    pub fn is_finished(&self) -> bool {
        if self.crossfade.is_some() {
            return false;
        }
        self.sink_a.as_ref()
            .map(|a| a.sink.empty())
            .unwrap_or(true)
    }

    pub fn loaded_path(&self) -> Option<&Path> { self.loaded_path.as_deref() }
    pub fn shuffle(&self) -> bool { self.shuffle }
    pub fn repeat(&self) -> RepeatMode { self.repeat }
    pub fn queue(&self) -> &[PathBuf] { &self.queue }
    pub fn index(&self) -> usize { self.index }

    pub fn peek_next_for_thread(&self) -> Option<(usize, PathBuf)> {
        self.peek_next()
    }

    pub fn play_next(&mut self) -> Option<PathBuf> {
        if self.queue.is_empty() { return None; }
        let next_idx = if self.shuffle && self.queue.len() > 1 {
            let mut idx;
            loop {
                idx = (rand::random::<u64>() as usize) % self.queue.len();
                if idx != self.index { break; }
            }
            idx
        } else {
            match self.repeat {
                RepeatMode::One => self.index,
                RepeatMode::All => (self.index + 1) % self.queue.len(),
                RepeatMode::Off => {
                    if self.index + 1 >= self.queue.len() { return None; }
                    self.index + 1
                }
            }
        };
        self.index = next_idx;
        let path = self.queue[next_idx].clone();
        self.cancel_crossfade();
        if self.play_path(&path).is_err() { self.stop(); return None; }
        Some(path)
    }

    pub fn play_previous(&mut self) -> Option<PathBuf> {
        if self.queue.is_empty() { return None; }
        let prev_idx = if self.index == 0 {
            if matches!(self.repeat, RepeatMode::All) { self.queue.len() - 1 } else { 0 }
        } else { self.index - 1 };
        self.index = prev_idx;
        let path = self.queue[prev_idx].clone();
        self.cancel_crossfade();
        if self.play_path(&path).is_err() { self.stop(); return None; }
        Some(path)
    }

    // ---- Crossfade / Gapless ----

    pub fn tick_advance(&mut self) -> AdvanceResult {
        if let Some(session) = self.crossfade.clone() {
            let out_mul = session.outgoing_multiplier();
            let in_mul = session.incoming_multiplier();
            if let Some(a) = &mut self.sink_a {
                a.sink.set_volume(a.base_volume * out_mul);
            }
            if let Some(b) = &mut self.sink_b {
                b.sink.set_volume(b.base_volume * in_mul);
            }

            if session.is_complete() {
                self.finish_crossfade();
                return AdvanceResult::TrackChanged;
            }
            return AdvanceResult::Continue;
        }

        let current_remaining = self.current_remaining();
        let crossfade_dur = Duration::from_secs_f32(self.crossfade_secs);

        if !crossfade_dur.is_zero() {
            if let Some(rem) = current_remaining {
                if rem <= crossfade_dur && self.preloaded_path.is_none() {
                    if let Some((_next_idx, next_path)) = self.peek_next() {
                        let began = self.begin_crossfade(next_path);
                        if began {
                            return AdvanceResult::Preloading;
                        }
                    }
                }
            }
        }

        let primary_empty = self.sink_a.as_ref().map(|a| a.sink.empty()).unwrap_or(true);
        if primary_empty {
            if let Some((_next_idx, next_path)) = self.peek_next() {
                if self.play_preloaded_or_next(next_path) {
                    return AdvanceResult::TrackChanged;
                }
            }
        }

        AdvanceResult::Continue
    }

    fn peek_next(&self) -> Option<(usize, PathBuf)> {
        if self.queue.is_empty() { return None; }
        let next_idx = if self.shuffle && self.queue.len() > 1 {
            let mut idx;
            loop {
                idx = (rand::random::<u64>() as usize) % self.queue.len();
                if idx != self.index { break; }
            }
            idx
        } else {
            match self.repeat {
                RepeatMode::One => self.index,
                RepeatMode::All => (self.index + 1) % self.queue.len(),
                RepeatMode::Off => {
                    if self.index + 1 >= self.queue.len() { return None; }
                    self.index + 1
                }
            }
        };
        self.queue.get(next_idx).map(|p| (next_idx, p.clone()))
    }

    fn consume_peeked(&mut self, path: &Path) -> Option<usize> {
        if let Some(idx) = self.queue.iter().position(|p| p == path) {
            self.index = idx;
            Some(idx)
        } else {
            None
        }
    }

    fn current_remaining(&self) -> Option<Duration> {
        let a = self.sink_a.as_ref()?;
        let total_ms = a.duration_ms? as f64;
        let total_duration = Duration::from_millis(total_ms as u64);
        let effective_total = total_duration.mul_f64(1.0 / self.speed as f64);
        let elapsed = a.sink.get_pos();
        effective_total.checked_sub(elapsed)
    }

    fn begin_crossfade(&mut self, next_path: PathBuf) -> bool {
        let crossfade_dur = Duration::from_secs_f32(self.crossfade_secs);
        if crossfade_dur.is_zero() {
            return false;
        }

        let source = match self.build_source_for_path(&next_path) {
            Ok(s) => s,
            Err(_) => return false,
        };

        let sink = match Sink::try_new(&self.handle) {
            Ok(s) => s,
            Err(_) => return false,
        };

        sink.set_volume(0.0);
        sink.append(BoxedSource::new(source));
        sink.play();

        self.sink_b = Some(ActiveSink {
            sink,
            base_volume: self.volume,
            path: next_path.clone(),
            is_primary: false,
            duration_ms: self.next_duration_ms,
        });
        self.preloaded_path = Some(next_path);
        self.crossfade = Some(CrossfadeSession::new(crossfade_dur));
        true
    }

    fn finish_crossfade(&mut self) {
        if let Some(a) = self.sink_a.take() {
            a.sink.stop();
        }

        if let Some(mut b) = self.sink_b.take() {
            b.is_primary = true;
            b.sink.set_volume(b.base_volume);
            let path = b.path.clone();
            let _ = self.consume_peeked(&path);
            self.sink_a = Some(b);
            self.loaded_path = Some(path);
        }

        self.crossfade = None;
        self.preloaded_path = None;
    }

    fn cancel_crossfade(&mut self) {
        if let Some(b) = self.sink_b.take() {
            b.sink.stop();
        }
        if let Some(a) = &mut self.sink_a {
            a.sink.set_volume(a.base_volume);
            a.is_primary = true;
        }
        self.crossfade = None;
        self.preloaded_path = None;
    }

    fn play_preloaded_or_next(&mut self, path: PathBuf) -> bool {
        if self.play_path(&path).is_ok() {
            self.consume_peeked(&path);
            true
        } else {
            false
        }
    }
}

pub enum AdvanceResult {
    Continue,
    Preloading,
    TrackChanged,
}

fn find_ffmpeg() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(exe);
            if candidate.exists() { return Some(candidate); }
        }
    }
    let candidates: &[&str] = if cfg!(windows) {
        &[
            r"C:\ProgramData\chocolatey\bin\ffmpeg.exe",
            r"C:\Program Files\ffmpeg\bin\ffmpeg.exe",
        ]
    } else if cfg!(target_os = "macos") {
        &["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg", "/usr/bin/ffmpeg"]
    } else {
        &["/usr/bin/ffmpeg", "/usr/local/bin/ffmpeg"]
    };
    for c in candidates {
        let p = PathBuf::from(c);
        if p.exists() { return Some(p); }
    }
    None
}

fn transcode_cache_dir() -> Result<PathBuf, AudioError> {
    let base = if cfg!(target_os = "windows") {
        std::env::var("LOCALAPPDATA").ok().map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var("HOME").ok().map(|h| PathBuf::from(h).join("Library/Caches"))
    } else {
        std::env::var("XDG_CACHE_HOME")
            .ok()
            .map(PathBuf::from)
            .or_else(|| std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".cache")))
    };
    base.map(|b| b.join("DesktopMusicPlayer").join("transcoded"))
        .ok_or_else(|| AudioError::Decode("could not determine cache directory".to_string()))
}

fn fnv1a_hex(s: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in s.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", hash)
}

pub fn clear_transcode_cache() -> Result<usize, String> {
    let dir = transcode_cache_dir().map_err(|e| e.to_string())?;
    if !dir.exists() { return Ok(0); }
    let mut count = 0usize;
    for entry in std::fs::read_dir(&dir).map_err(|e| e.to_string())? {
        if let Ok(entry) = entry {
            if entry.path().is_file() && std::fs::remove_file(entry.path()).is_ok() {
                count += 1;
            }
        }
    }
    Ok(count)
}