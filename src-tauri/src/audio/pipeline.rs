use rodio::source::SeekError;
use rodio::Source;
use std::time::Duration;

use super::eq::{build_eq_source, NUM_BANDS};
use super::visualizer::{TapSource, VisualizerTap};

/// A boxed, Send-safe `Source` that itself implements `Source`. Exists so
/// we can chain rodio's combinators across type-erased boundaries without
/// monomorphizing every permutation.
pub struct BoxedSource(Box<dyn Source<Item = f32> + Send>);

impl BoxedSource {
    pub fn new(inner: Box<dyn Source<Item = f32> + Send>) -> Self {
        Self(inner)
    }
}

impl Iterator for BoxedSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        self.0.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl Source for BoxedSource {
    fn current_frame_len(&self) -> Option<usize> { self.0.current_frame_len() }
    fn channels(&self) -> u16 { self.0.channels() }
    fn sample_rate(&self) -> u32 { self.0.sample_rate() }
    fn total_duration(&self) -> Option<Duration> { self.0.total_duration() }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.0.try_seek(pos)
    }
}

#[derive(Clone)]
pub struct SourceOpts {
    pub speed: f32,
    pub replaygain_gain: Option<f32>,
    pub eq_gains: Option<[f32; NUM_BANDS]>,
    pub visualizer: Option<VisualizerTap>,
}

/// Build the transform chain:
///   base → ReplayGain amplify → EQ → speed → visualizer tap → sink
///
/// ReplayGain is applied first (level normalization), then EQ shapes
/// frequencies, then speed resamples, then the tap captures the final
/// signal for visualization.
pub fn build_source(
    base: Box<dyn Source<Item = f32> + Send>,
    opts: &SourceOpts,
) -> Box<dyn Source<Item = f32> + Send> {
    let mut src: Box<dyn Source<Item = f32> + Send> = base;

    if let Some(gain) = opts.replaygain_gain {
        if (gain - 1.0).abs() > 0.001 {
            src = Box::new(BoxedSource::new(src).amplify(gain));
        }
    }

    if let Some(eq_gains) = opts.eq_gains {
        let boxed = BoxedSource::new(src);
        src = Box::new(build_eq_source(boxed, eq_gains));
    }

    if (opts.speed - 1.0).abs() > 0.001 {
        src = Box::new(BoxedSource::new(src).speed(opts.speed));
    }

    if let Some(tap) = &opts.visualizer {
        let boxed = BoxedSource::new(src);
        src = Box::new(TapSource::new(boxed, tap.clone()));
    }

    src
}