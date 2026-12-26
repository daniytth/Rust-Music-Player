use cpal::traits::{DeviceTrait, HostTrait};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("output device unavailable: {0}")] Device(String),
    #[error("decode failed: {0}")] Decode(String),
    #[error("no track loaded")] NoTrack,
    #[error("seek not supported")] SeekUnsupported,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode { Off, All, One }

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevice {
    /// Empty string means "system default" (follow whatever the OS picks).
    pub name: String,
    pub display_name: String,
    pub is_default: bool,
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

pub struct AudioEngine {
    sink: Option<Sink>,
    handle: OutputStreamHandle,
    queue: Vec<PathBuf>,
    index: usize,
    volume: f32,
    shuffle: bool,
    repeat: RepeatMode,
    loaded_path: Option<PathBuf>,
    transcoded_path: Option<PathBuf>,
    _stream_guard: StreamGuard,
}

/// Spawn the audio thread for the requested device. Returns the handle,
/// the shutdown guard, and the name of the device that was *actually*
/// opened (None if system default was used — including fallback).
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
                                eprintln!(
                                    "[audio] failed to open '{}': {}, using system default",
                                    name, e
                                );
                                OutputStream::try_default()
                                    .map(|(s, h)| (s, h, None))
                                    .map_err(|e2| e2.to_string())
                            }
                        },
                        None => {
                            eprintln!(
                                "[audio] device '{}' not found, using system default",
                                name
                            );
                            OutputStream::try_default()
                                .map(|(s, h)| (s, h, None))
                                .map_err(|e| e.to_string())
                        }
                    }
                }
            };

        match result {
            Ok((stream, handle, actual)) => {
                if handle_tx.send(Ok((handle, actual))).is_err() {
                    return;
                }
                let _ = shutdown_rx.recv();
                drop(stream);
            }
            Err(e) => {
                let _ = handle_tx.send(Err(e));
            }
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
            sink: None,
            handle,
            queue: Vec::new(),
            index: 0,
            volume: 1.0,
            shuffle: false,
            repeat: RepeatMode::Off,
            loaded_path: None,
            transcoded_path: None,
            _stream_guard: guard,
        })
    }

    /// Change the output device. Stops current playback, opens the new
    /// stream, and resumes the same track at the same position.
    /// Returns the actual device used (None = system default, e.g. fallback).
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
                    if let Some(s) = &self.sink {
                        s.pause();
                    }
                }
                let _ = self.seek(current_position);
            }
        }

        Ok(actual)
    }

    pub fn set_queue(&mut self, queue: Vec<PathBuf>, index: usize) {
        self.queue = queue;
        self.index = index.min(self.queue.len().saturating_sub(1));
    }

    pub fn play_path(&mut self, path: &Path) -> Result<(), AudioError> {
        self.stop();

        let direct_err = match self.try_play_direct(path) {
            Ok(()) => {
                self.loaded_path = Some(path.to_path_buf());
                return Ok(());
            }
            Err(e) => e,
        };

        match self.try_play_via_ffmpeg(path) {
            Ok(()) => {
                self.loaded_path = Some(path.to_path_buf());
                Ok(())
            }
            Err(fallback_err) => Err(AudioError::Decode(format!(
                "direct: {direct_err}; ffmpeg fallback: {fallback_err}"
            ))),
        }
    }

    fn try_play_direct(&mut self, path: &Path) -> Result<(), AudioError> {
        let sink = Sink::try_new(&self.handle)
            .map_err(|e| AudioError::Device(e.to_string()))?;

        let file = File::open(path).map_err(|e| {
            AudioError::Decode(format!("{} ({})", path.display(), e))
        })?;
        let reader = BufReader::new(file);

        let decoder_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            Decoder::new(reader)
        }));

        let source = match decoder_result {
            Ok(Ok(s)) => s,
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

        sink.set_volume(self.volume);
        sink.append(source);
        sink.play();
        self.sink = Some(sink);
        Ok(())
    }

    fn try_play_via_ffmpeg(&mut self, path: &Path) -> Result<(), AudioError> {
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

        self.try_play_direct(&temp_path)?;
        self.transcoded_path = Some(temp_path);
        Ok(())
    }

    pub fn toggle_pause(&self) {
        if let Some(s) = &self.sink {
            if s.is_paused() { s.play(); } else { s.pause(); }
        }
    }

    pub fn stop(&mut self) {
        if let Some(s) = self.sink.take() { s.stop(); }
        self.loaded_path = None;
        self.transcoded_path = None;
    }

    pub fn seek(&self, pos: Duration) -> Result<(), AudioError> {
        self.sink.as_ref().ok_or(AudioError::NoTrack)?
            .try_seek(pos).map_err(|_| AudioError::SeekUnsupported)
    }

    pub fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 1.5);
        if let Some(s) = &self.sink { s.set_volume(self.volume); }
    }

    pub fn set_shuffle(&mut self, on: bool) { self.shuffle = on; }
    pub fn set_repeat(&mut self, mode: RepeatMode) { self.repeat = mode; }

    pub fn position(&self) -> Duration {
        self.sink.as_ref().map(|s| s.get_pos()).unwrap_or(Duration::ZERO)
    }

    pub fn is_playing(&self) -> bool {
        self.sink.as_ref().map(|s| !s.is_paused() && !s.empty()).unwrap_or(false)
    }

    pub fn is_finished(&self) -> bool {
        self.sink.as_ref().map(|s| s.empty()).unwrap_or(false)
    }

    pub fn loaded_path(&self) -> Option<&Path> { self.loaded_path.as_deref() }
    pub fn shuffle(&self) -> bool { self.shuffle }
    pub fn repeat(&self) -> RepeatMode { self.repeat }
    pub fn queue(&self) -> &[PathBuf] { &self.queue }
    pub fn index(&self) -> usize { self.index }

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
        if self.play_path(&path).is_err() { self.stop(); return None; }
        Some(path)
    }
}

// ---- ffmpeg helpers ----

fn find_ffmpeg() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(exe);
            if candidate.exists() {
                return Some(candidate);
            }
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
        if p.exists() {
            return Some(p);
        }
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
    if !dir.exists() {
        return Ok(0);
    }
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