use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops an audio event or a music track, or a part of how the game plays it (09-zero-hour.md,
/// Sound).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum SoundDropCause {
    /// An event a weapon, an effect, an object or a map's script names, or a track such a script
    /// names, that no audio file defines.
    NoEvent,
    /// A file an event or a track names that no archive holds; one of none is dropped whole.
    NoFile,
    /// A file that does not decode as a WAV of 16-bit PCM or 4-bit IMA ADPCM, or a track's as an
    /// MP3.
    Encoding,
    /// An event of other sounds by the time of day.
    TimeOfDay,
    /// An event whose delay's, pitch's, range's or low pass's numbers do not hold, played with no
    /// delay, at its own pitch, flat, or unfiltered.
    Numbers,
}
