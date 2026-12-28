use parking_lot::Mutex;
use rodio::Source;
use rustfft::{num_complex::Complex, FftPlanner};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

use super::pipeline::BoxedSource;

const FFT_SIZE: usize = 1024;
const BIN_COUNT: usize = 64;
const WAVE_SAMPLES: usize = 128;
const BUFFER_CAPACITY: usize = FFT_SIZE * 2;
const BATCH_SIZE: usize = 256;

#[derive(Clone)]
pub struct VisualizerTap {
    buffer: Arc<Mutex<Vec<f32>>>,
    enabled: Arc<AtomicBool>,
    sample_rate: Arc<AtomicU32>,
}

impl VisualizerTap {
    pub fn new() -> Self {
        Self {
            buffer: Arc::new(Mutex::new(Vec::with_capacity(BUFFER_CAPACITY))),
            enabled: Arc::new(AtomicBool::new(false)),
            sample_rate: Arc::new(AtomicU32::new(44100)),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
        if !enabled {
            self.buffer.lock().clear();
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_sample_rate(&self, rate: u32) {
        self.sample_rate.store(rate, Ordering::Relaxed);
    }

    pub fn clear(&self) {
        self.buffer.lock().clear();
    }

    /// Batch-push mono-mixed samples. Called from the audio thread every
    /// `BATCH_SIZE` samples — amortizes the lock cost.
    pub fn push_batch(&self, samples: &[f32]) {
        if !self.is_enabled() {
            return;
        }
        let mut buf = self.buffer.lock();
        buf.extend_from_slice(samples);
        if buf.len() > BUFFER_CAPACITY {
            let excess = buf.len() - BUFFER_CAPACITY;
            buf.drain(0..excess);
        }
    }

    fn snapshot(&self, count: usize) -> Vec<f32> {
        let buf = self.buffer.lock();
        let len = buf.len();
        if len == 0 {
            return Vec::new();
        }
        let start = if len >= count { len - count } else { 0 };
        buf[start..].to_vec()
    }

    /// Return `BIN_COUNT` normalized magnitudes in [0, 1].
    /// Returns all-zeros if the buffer doesn't have enough samples yet.
    pub fn spectrum(&self) -> Vec<f32> {
        let samples = self.snapshot(FFT_SIZE);
        if samples.len() < FFT_SIZE {
            return vec![0.0; BIN_COUNT];
        }

        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);

        let mut buffer: Vec<Complex<f32>> = (0..FFT_SIZE)
            .map(|i| {
                let w = 0.5
                    * (1.0
                        - (2.0 * std::f32::consts::PI * i as f32 / FFT_SIZE as f32).cos());
                Complex::new(samples[i] * w, 0.0)
            })
            .collect();

        fft.process(&mut buffer);

        // Positive-frequency magnitudes
        let mut mags = Vec::with_capacity(FFT_SIZE / 2);
        for i in 0..(FFT_SIZE / 2) {
            let c = buffer[i];
            mags.push((c.re * c.re + c.im * c.im).sqrt());
        }

        // Subsample to BIN_COUNT, log-compress, normalize.
        let usable = mags.len().saturating_sub(4);
        let stride = (usable / BIN_COUNT).max(1);
        let mut bins = Vec::with_capacity(BIN_COUNT);
        for i in 0..BIN_COUNT {
            let start = 4 + i * stride;
            let end = (start + stride).min(mags.len());
            if start >= mags.len() {
                bins.push(0.0);
                continue;
            }
            let avg: f32 =
                mags[start..end].iter().sum::<f32>() / (end - start).max(1) as f32;
            // Perceptual: log compress so highs are visible
            let compressed = (1.0 + avg * 12.0).ln() / (1.0 + 12.0_f32).ln();
            bins.push(compressed.clamp(0.0, 1.0));
        }
        bins
    }

    /// Return `WAVE_SAMPLES` raw mono samples in [-1, 1] for waveform view.
    pub fn waveform(&self) -> Vec<f32> {
        let samples = self.snapshot(WAVE_SAMPLES * 4);
        if samples.len() < WAVE_SAMPLES * 4 {
            return vec![0.0; WAVE_SAMPLES];
        }
        (0..WAVE_SAMPLES)
            .map(|i| samples[i * 4].clamp(-1.0, 1.0))
            .collect()
    }
}

pub struct TapSource {
    inner: BoxedSource,
    tap: VisualizerTap,
    channels: u16,
    channel_index: u16,
    sample_accumulator: f32,
    local_buf: Vec<f32>,
}

impl TapSource {
    pub fn new(inner: BoxedSource, tap: VisualizerTap) -> Self {
        let channels = inner.channels();
        tap.set_sample_rate(inner.sample_rate());
        Self {
            inner,
            tap,
            channels,
            channel_index: 0,
            sample_accumulator: 0.0,
            local_buf: Vec::with_capacity(BATCH_SIZE),
        }
    }
}

impl Iterator for TapSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let sample = self.inner.next()?;
        if self.tap.is_enabled() {
            self.sample_accumulator += sample;
            self.channel_index += 1;
            if self.channel_index >= self.channels {
                let mono = self.sample_accumulator / self.channels as f32;
                self.local_buf.push(mono);
                self.sample_accumulator = 0.0;
                self.channel_index = 0;

                if self.local_buf.len() >= BATCH_SIZE {
                    self.tap.push_batch(&self.local_buf);
                    self.local_buf.clear();
                }
            }
        }
        Some(sample)
    }
}

impl Source for TapSource {
    fn current_frame_len(&self) -> Option<usize> { self.inner.current_frame_len() }
    fn channels(&self) -> u16 { self.inner.channels() }
    fn sample_rate(&self) -> u32 { self.inner.sample_rate() }
    fn total_duration(&self) -> Option<std::time::Duration> { self.inner.total_duration() }
    fn try_seek(&mut self, pos: std::time::Duration) -> Result<(), rodio::source::SeekError> {
        self.tap.clear();
        self.local_buf.clear();
        self.sample_accumulator = 0.0;
        self.channel_index = 0;
        self.inner.try_seek(pos)
    }
}