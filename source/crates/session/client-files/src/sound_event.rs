use std::num::NonZeroU16;

use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

/// A sound an effect plays and a look's voice names (02-engine-core.md, An event is the game's, as
/// data): its files, one for each loop of a play, as `pick` draws it; the files a play starts with,
/// `attack`, and ends with, `decay`, one of each drawn, none for none; the delay before a play's
/// start and before each loop's file, in milliseconds, drawn between its two; its loops; its
/// volume, from 0 to 1, and the share of it a play may lose, a play's volume drawn between
/// `volume × (1 − loss)` and `volume`; its pitch's range, a play's rate drawn between its two, 1
/// the file's own; its limit of plays at once, none for no limit; its range, none for a flat
/// sound; its class (02-engine-core.md, The speech is a class of its own); who hears it
/// (02-engine-core.md, A play is its portions), and which of its positional plays
/// the player does not hear (02-engine-core.md, A sound is not heard past its range or where its
/// player does not see); and the low pass of a
/// positional play that starts off the screen, the share of its file's highest frequency it lets
/// through, none for none (02-engine-core.md, A play off the screen is muffled).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundEvent {
    pub files: Vec<PackagePath>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attack: Vec<PackagePath>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decay: Vec<PackagePath>,
    #[serde(default, skip_serializing_if = "is_no_delay")]
    pub delay_ms: [u32; 2],
    #[serde(default, skip_serializing_if = "SoundLoops::is_once")]
    pub loops: SoundLoops,
    #[serde(default)]
    pub pick: SoundPick,
    pub volume: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub loss: f32,
    #[serde(default = "SoundEvent::own_pitch")]
    pub pitch: [f32; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<SoundLimit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<SoundRange>,
    #[serde(default, skip_serializing_if = "SoundClass::is_effect")]
    pub class: SoundClass,
    pub heard_by: Hearers,
    #[serde(default, skip_serializing_if = "SoundCull::is_never")]
    pub cull: SoundCull,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low_pass: Option<f32>,
}

/// Which positional plays of a sound the player does not hear (02-engine-core.md, A sound is not
/// heard past its range or where its player does not see): none, as a flat sound's; one from its
/// range's end on from the listener, as it starts and as it plays; or that one, and one that starts
/// where its player does not see.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundCull {
    #[default]
    Never,
    Far,
    FarOrUnseen,
}

/// The class a sound plays in, whose volume it takes: an effect's, flat or positional by its
/// range, or the speech's, flat, as Zero Hour's dialog streams at the speech's volume
/// (02-engine-core.md, The speech is a class of its own).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundClass {
    #[default]
    Effect,
    Speech,
}

/// How a play draws its file: at random, never the last one again of a list of more than two, as
/// `AudioEventRTS::generateFilename` draws it; or each in turn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundPick {
    #[default]
    Random,
    InTurn,
}

/// How many of its files a play plays, one after another: a count, or for as long as what holds
/// it asks, as a weapon's shots hold its fire's loop (02-engine-core.md, A loop is held).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundLoops {
    Times(NonZeroU16),
    Held,
}

/// The most plays of an event at once, past which a new play is dropped, or, when it
/// `interrupt`s, stops the oldest, as `MilesAudioManager::doesViolateLimit` counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundLimit {
    pub count: NonZeroU16,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interrupt: bool,
}

/// A positional sound's range: the distance in meters up to which it plays at its full volume, and
/// the distance at which it falls silent (02-engine-core.md, A sound falls off as the release
/// game's and fades to its range's end).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundRange {
    pub full: f32,
    pub silent: f32,
}

/// Who hears a sound, by the relation of its source's owner to the player: the owner alone, its
/// allies but the owner, its enemies, or everyone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hearers {
    Owner,
    Allies,
    Enemies,
    Everyone,
}

impl SoundEvent {
    /// Whether it holds: a file at least, a delay's range in order, a volume and a loss of 0 to 1,
    /// a pitch's range of rates above 0 in order, a range from no distance below 0 to one past
    /// it, each finite, a cull of a range alone, a speech of no range, and a low pass above 0 to
    /// 1.
    pub fn holds(&self) -> bool {
        let share = |share: f32| (0.0..=1.0).contains(&share);
        let [low, high] = self.pitch;
        let [soonest, latest] = self.delay_ms;
        !self.files.is_empty()
            && soonest <= latest
            && share(self.volume)
            && share(self.loss)
            && low > 0.0
            && low <= high
            && high.is_finite()
            && self.range.is_none_or(SoundRange::holds)
            && (self.range.is_some() || self.cull.is_never())
            && (self.range.is_none() || self.class.is_effect())
            && self
                .low_pass
                .is_none_or(|share| share > 0.0 && share <= 1.0)
    }

    const fn own_pitch() -> [f32; 2] {
        [1.0, 1.0]
    }
}

impl SoundCull {
    /// Whether it culls no play, which the file leaves out.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `skip_serializing_if` passes a reference"
    )]
    const fn is_never(&self) -> bool {
        matches!(self, Self::Never)
    }
}

impl SoundClass {
    /// Whether it is an effect's, which the file leaves out.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `skip_serializing_if` passes a reference"
    )]
    const fn is_effect(&self) -> bool {
        matches!(self, Self::Effect)
    }
}

impl SoundLoops {
    /// A play of one file.
    pub const ONCE: Self = Self::Times(NonZeroU16::MIN);

    /// Whether it is a play of one file, which the file leaves out.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `skip_serializing_if` passes a reference"
    )]
    const fn is_once(&self) -> bool {
        matches!(self, Self::Times(times) if times.get() == 1)
    }
}

impl Default for SoundLoops {
    fn default() -> Self {
        Self::ONCE
    }
}

impl SoundRange {
    /// Whether its full range is of no distance below 0 and its silence past it, each finite.
    pub fn holds(self) -> bool {
        self.full >= 0.0 && self.silent > self.full && self.silent.is_finite()
    }
}

/// Whether `share` is 0, which the file leaves out.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `skip_serializing_if` passes a reference"
)]
fn is_zero(share: &f32) -> bool {
    *share == 0.0
}

/// Whether `delay_ms` waits for no time, which the file leaves out.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `skip_serializing_if` passes a reference"
)]
const fn is_no_delay(delay_ms: &[u32; 2]) -> bool {
    matches!(delay_ms, [0, 0])
}
