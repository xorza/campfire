use std::f64::consts::PI;
use std::num::NonZeroUsize;
use std::time::Duration;

use rodio::{ChannelCount, Sample, SampleRate, Source};

/// A source through a second order low pass, each channel by its own history, as its samples come
/// interleaved (02-engine-core.md, A play off the screen is muffled): the low pass of the
/// [Audio EQ Cookbook](https://webaudio.github.io/Audio-EQ-Cookbook/audio-eq-cookbook.html), of a
/// Q of a half, the highest of no resonance.
#[derive(Debug)]
pub(super) struct LowPass<S> {
    source: S,
    factors: Factors,
    histories: Box<[History]>,
    /// The channel of the next sample.
    channel: usize,
}

/// The factors of the low pass's difference equation, over its `a0`; `b2` is `b0`.
#[derive(Debug, Clone, Copy)]
struct Factors {
    b0: f32,
    b1: f32,
    a1: f32,
    a2: f32,
}

/// What a channel's samples so far add to its next two, as the transposed direct form 2 keeps them.
#[derive(Debug, Clone, Copy, Default)]
struct History {
    next: f32,
    after: f32,
}

impl<S: Source> LowPass<S> {
    /// `source` through a low pass that lets `share` of its highest frequency, half its rate,
    /// through. A source keeps its rate and its channels, as a file does.
    pub(super) fn new(source: S, share: f32) -> Self {
        debug_assert!(share > 0.0, "a low pass lets a share through");
        debug_assert!(share < 1.0, "a low pass of all it hears is none");
        let channels = NonZeroUsize::from(source.channels());
        Self {
            source,
            factors: Factors::of(share),
            histories: vec![History::default(); channels.get()].into(),
            channel: 0,
        }
    }
}

impl Factors {
    /// Those of a cutoff at `share` of half the rate.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a factor of a sample has a sample's precision"
    )]
    fn of(share: f32) -> Self {
        let (sin, cos) = (PI * f64::from(share)).sin_cos();
        let a0 = 1.0 + sin;
        Self {
            b0: ((1.0 - cos) / 2.0 / a0) as f32,
            b1: ((1.0 - cos) / a0) as f32,
            a1: (-2.0 * cos / a0) as f32,
            a2: ((1.0 - sin) / a0) as f32,
        }
    }
}

impl History {
    /// The output of `sample`.
    fn pass(&mut self, factors: Factors, sample: f32) -> f32 {
        let Factors { b0, b1, a1, a2 } = factors;
        let out = b0 * sample + self.next;
        self.next = b1 * sample - a1 * out + self.after;
        self.after = b0 * sample - a2 * out;
        out
    }
}

impl<S: Source> Iterator for LowPass<S> {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        let sample = self.source.next()?;
        let out = self.histories[self.channel].pass(self.factors, sample);
        self.channel = (self.channel + 1) % self.histories.len();
        Some(out)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.source.size_hint()
    }
}

impl<S: Source> Source for LowPass<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.source.current_span_len()
    }

    fn channels(&self) -> ChannelCount {
        self.source.channels()
    }

    fn sample_rate(&self) -> SampleRate {
        self.source.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.source.total_duration()
    }
}
