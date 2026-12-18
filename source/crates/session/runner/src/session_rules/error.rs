use std::num::NonZeroU32;

use campfire_common::Version;
use campfire_mode::HostPickError;
use campfire_visibility::VisibilityDecodeError;
use thiserror::Error;

/// Why session terms do not name a session of a mode's packages on this release. Terms come from
/// a server or a published log, so each is an expected failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TermsError {
    /// The terms name another engine release than this one.
    #[error("the session runs on engine release {0}, not this one")]
    OtherRelease(Version),
    /// The packages are another mode than the one the terms name.
    #[error("the mode is not the one the session names")]
    OtherMode,
    /// The packages loaded another map than the one the terms name.
    #[error("the map is not the one the session names")]
    OtherMap,
    /// The packages' dependencies are others than the ones the terms name.
    #[error("the dependencies are not the ones the session names")]
    OtherDependencies,
    /// The terms let a payload hold `max` bytes, fewer than the `least` the engine's inputs need
    /// (05-protocol-spec.md, A session's terms hold every input).
    #[error("a payload of at most {max} bytes, and the engine's inputs need {least}")]
    PayloadTooSmall { max: u32, least: u32 },
    /// The tick rate the terms fix is outside the mode's range.
    #[error("{0} ticks a second is outside the mode's range")]
    TickRate(NonZeroU32),
    /// The terms plan `player_slots` player slots, none or more than the `most` the mode's teams
    /// have.
    #[error("{player_slots} player slots, and the mode's teams have {most}")]
    PlayerSlots { player_slots: u64, most: u64 },
    /// The visibility the terms carry does not read.
    #[error("the visibility")]
    Visibility(#[source] VisibilityDecodeError),
    /// The visibility the terms carry sets what the mode does not leave to the host.
    #[error("the visibility sets what the mode does not leave to the host")]
    OtherVisibility,
    /// The picks the terms carry are none of the mode's options or player slots' choices.
    #[error("the host's picks")]
    Picks(#[from] HostPickError),
    /// The terms of a session on a map of players plan other player slots, picks or teams than
    /// the map's players fix (campaign.md, A map declares its players).
    #[error("the player slots, their picks or their teams are not the map's players'")]
    OtherPlayers,
}
