use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bevy::asset::Asset;
use bevy::audio::{AudioSource, Decodable};
use bevy::reflect::TypePath;
use rodio::source::{BltFilter, FromIter, Zero, from_iter};
use rodio::{ChannelCount, Sample, SampleRate, Source};

use crate::view::sounds::event_files::EventSources;
use crate::view::sounds::play_portions::{PlayPortions, Portion};

/// A play of a sound as one source of Bevy's audio, its portions one after another, each file
/// starting on the sample after the last one's end (02-engine-core.md, A play is one source): the
/// sources of its event, its portions as they stand at its start, its stop, and the share of each
/// file's highest frequency its low pass lets through, none for none (02-engine-core.md, A play off
/// the screen is muffled).
#[derive(Asset, TypePath, Debug)]
pub(super) struct SoundPlay {
    sources: Arc<EventSources>,
    portions: PlayPortions,
    stop: PlayStop,
    low_pass: Option<f32>,
}

/// A play's stop, which its holder asks and its source reads as it takes its next portion.
#[derive(Debug, Clone, Default)]
pub(super) struct PlayStop(Arc<AtomicBool>);

/// The portions of a play as its source takes them, each made as the one before ends.
#[derive(Debug)]
pub(super) struct PlayDecoder {
    sources: Arc<EventSources>,
    portions: PlayPortions,
    stop: PlayStop,
    low_pass: Option<f32>,
}

/// A file's decoder.
type FileDecoder = <AudioSource as Decodable>::Decoder;

/// A portion's samples: a file's, decoded, as they are or through a low pass, or a silence's.
pub(super) enum PortionSource {
    File(FileDecoder),
    Muffled(BltFilter<FileDecoder>),
    Silence(Zero),
}

/// The rate of a silence's samples, a whole count of them a millisecond, which the output's
/// resampling takes as any file's.
const SILENCE_RATE: SampleRate = SampleRate::new(48_000).unwrap();
const SILENCE_PER_MS: u128 = 48;

impl SoundPlay {
    /// A play of `portions` of the sources `sources`, stopped by `stop`, of no low pass.
    pub(super) const fn new(
        sources: Arc<EventSources>,
        portions: PlayPortions,
        stop: PlayStop,
    ) -> Self {
        Self {
            sources,
            portions,
            stop,
            low_pass: None,
        }
    }

    /// It, each file through a low pass that lets `share` of its highest frequency through.
    pub(super) fn muffled(self, share: f32) -> Self {
        debug_assert!(share > 0.0 && share <= 1.0, "a low pass's share");
        Self {
            low_pass: Some(share),
            ..self
        }
    }
}

impl Decodable for SoundPlay {
    type Decoder = FromIter<PlayDecoder>;

    fn decoder(&self) -> Self::Decoder {
        from_iter(PlayDecoder {
            sources: Arc::clone(&self.sources),
            portions: self.portions.clone(),
            stop: self.stop.clone(),
            low_pass: self.low_pass,
        })
    }
}

impl PlayStop {
    /// Asks the play to stop: its file playing ends, then its decay plays.
    pub(super) fn stop(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether its play was asked to stop.
    pub(super) fn is_stopped(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

impl Iterator for PlayDecoder {
    type Item = PortionSource;

    fn next(&mut self) -> Option<PortionSource> {
        let sources = &*self.sources;
        let file = match self.portions.next(self.stop.is_stopped())? {
            Portion::Wait(wait) => return Some(PortionSource::silence(wait)),
            Portion::Attack(at) => &sources.attack[at],
            Portion::File(at) => &sources.files[at],
            Portion::Decay(at) => &sources.decay[at],
        };
        Some(PortionSource::file(file.decoder(), self.low_pass))
    }
}

impl PortionSource {
    /// The samples of `file`, through a low pass that lets `low_pass` of its highest frequency,
    /// half its rate, through, as `LowPassCutoff` names the share of frequencies heard; as they are
    /// of none.
    fn file(file: FileDecoder, low_pass: Option<f32>) -> Self {
        match low_pass {
            None => Self::File(file),
            Some(share) => {
                let cutoff = cutoff_hz(file.sample_rate(), share);
                Self::Muffled(file.low_pass(cutoff))
            }
        }
    }

    /// A silence of `wait`.
    fn silence(wait: Duration) -> Self {
        let samples = usize::try_from(wait.as_millis() * SILENCE_PER_MS).expect("a wait's samples");
        Self::Silence(Zero::new_samples(ChannelCount::MIN, SILENCE_RATE, samples))
    }
}

impl fmt::Debug for PortionSource {
    /// Its kind and its silence: a decoder shows nothing more.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(_) => f.write_str("File"),
            Self::Muffled(_) => f.write_str("Muffled"),
            Self::Silence(silence) => f.debug_tuple("Silence").field(silence).finish(),
        }
    }
}

impl Iterator for PortionSource {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        match self {
            Self::File(file) => file.next(),
            Self::Muffled(file) => file.next(),
            Self::Silence(silence) => silence.next(),
        }
    }
}

impl Source for PortionSource {
    fn current_span_len(&self) -> Option<usize> {
        match self {
            Self::File(file) => file.current_span_len(),
            Self::Muffled(file) => file.current_span_len(),
            Self::Silence(silence) => silence.current_span_len(),
        }
    }

    fn channels(&self) -> ChannelCount {
        match self {
            Self::File(file) => file.channels(),
            Self::Muffled(file) => file.channels(),
            Self::Silence(silence) => silence.channels(),
        }
    }

    fn sample_rate(&self) -> SampleRate {
        match self {
            Self::File(file) => file.sample_rate(),
            Self::Muffled(file) => file.sample_rate(),
            Self::Silence(silence) => silence.sample_rate(),
        }
    }

    fn total_duration(&self) -> Option<Duration> {
        match self {
            Self::File(file) => file.total_duration(),
            Self::Muffled(file) => file.total_duration(),
            Self::Silence(silence) => silence.total_duration(),
        }
    }
}

/// The cutoff of a low pass that lets `share` of the highest frequency of a file of `rate`, half
/// its rate, through, in whole hertz, 1 at least.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a share of a rate is a frequency of a u32's range, cut to a whole hertz"
)]
pub(super) fn cutoff_hz(rate: SampleRate, share: f32) -> u32 {
    let highest = f64::from(rate.get()) / 2.0;
    (highest * f64::from(share)).max(1.0) as u32
}
