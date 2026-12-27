use rodio::source::SeekError;
use rodio::Source;
use std::time::Duration;

/// A boxed, Send-safe `Source` that itself implements `Source`. Exists so
/// we can chain rodio's combinators (`.amplify()`, `.speed()`, later
/// `.low_pass()` etc.) across type-erased boundaries without monomorphizing
/// every permutation.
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
    fn current_frame_len(&self) -> Option<usize> {
        self.0.current_frame_len()
    }

    fn channels(&self) -> u16 {
        self.0.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.0.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.0.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.0.try_seek(pos)
    }
}

#[derive(Clone, Copy)]
pub struct SourceOpts {
    /// Playback speed multiplier (1.0 = normal). Clamped to 0.5–2.0 by caller.
    pub speed: f32,
    /// Linear volume multiplier from ReplayGain, or None for no RG adjustment.
    pub replaygain_gain: Option<f32>,
}

/// Build the transform chain:
///   base decoder → ReplayGain amplify → speed resample → sink
///
/// ReplayGain is applied first so the volume level is consistent before
/// speed resampling (which doesn't change amplitude). When speed == 1.0,
/// rodio's `.speed()` is skipped entirely so seeking keeps working via
/// the source's native `try_seek`.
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

    if (opts.speed - 1.0).abs() > 0.001 {
        src = Box::new(BoxedSource::new(src).speed(opts.speed));
    }

    src
}