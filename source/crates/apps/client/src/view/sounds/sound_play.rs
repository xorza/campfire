use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use bevy::asset::Asset;
use bevy::audio::{AudioSource, Decodable};
use bevy::reflect::TypePath;
use rodio::source::{FromIter, Zero, from_iter};
use rodio::{ChannelCount, Sample, SampleRate, Source};

use crate::view::sounds::event_files::EventSources;
use crate::view::sounds::play_portions::{PlayPortions, Portion};

/// A play of a sound as one source of Bevy's audio, its portions one after another, each file
/// starting on the sample after the last one's end (eva-and-sound.md, A play is one source): the
/// sources of its event, its portions as they stand at its start, and its stop.
#[derive(Asset, TypePath, Debug)]
pub(super) struct SoundPlay {
    sources: Arc<EventSources>,
    portions: PlayPortions,
    stop: PlayStop,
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
}

/// A portion's samples: a file's, decoded, or a silence's.
pub(super) enum PortionSource {
    File(<AudioSource as Decodable>::Decoder),
    Silence(Zero),
}

/// The rate of a silence's samples, a whole count of them a millisecond, which the output's
/// resampling takes as any file's.
const SILENCE_RATE: SampleRate = SampleRate::new(48_000).unwrap();
const SILENCE_PER_MS: u128 = 48;

impl SoundPlay {
    /// A play of `portions` of the sources `sources`, stopped by `stop`.
    pub(super) const fn new(
        sources: Arc<EventSources>,
        portions: PlayPortions,
        stop: PlayStop,
    ) -> Self {
        Self {
            sources,
            portions,
            stop,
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
        Some(match self.portions.next(self.stop.is_stopped())? {
            Portion::Wait(wait) => PortionSource::silence(wait),
            Portion::Attack(at) => PortionSource::File(sources.attack[at].decoder()),
            Portion::File(at) => PortionSource::File(sources.files[at].decoder()),
            Portion::Decay(at) => PortionSource::File(sources.decay[at].decoder()),
        })
    }
}

impl PortionSource {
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
            Self::Silence(silence) => f.debug_tuple("Silence").field(silence).finish(),
        }
    }
}

impl Iterator for PortionSource {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        match self {
            Self::File(file) => file.next(),
            Self::Silence(silence) => silence.next(),
        }
    }
}

impl Source for PortionSource {
    fn current_span_len(&self) -> Option<usize> {
        match self {
            Self::File(file) => file.current_span_len(),
            Self::Silence(silence) => silence.current_span_len(),
        }
    }

    fn channels(&self) -> ChannelCount {
        match self {
            Self::File(file) => file.channels(),
            Self::Silence(silence) => silence.channels(),
        }
    }

    fn sample_rate(&self) -> SampleRate {
        match self {
            Self::File(file) => file.sample_rate(),
            Self::Silence(silence) => silence.sample_rate(),
        }
    }

    fn total_duration(&self) -> Option<Duration> {
        match self {
            Self::File(file) => file.total_duration(),
            Self::Silence(silence) => silence.total_duration(),
        }
    }
}
