use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops an object's contain module, or a part of one (09-zero-hour.md, Transports
/// and garrisons).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum ContainDropCause {
    /// An `OpenContain`.
    Open,
    /// A `CaveContain`, a map's cave that links to others.
    Cave,
    /// A `RailedTransportContain`, a train.
    RailedTransport,
    /// A rider of a `RiderChangeContain`, the combat cycle's, of an object of no type that rides,
    /// or whose model condition and weapon set condition are no rider's of one number.
    RiderChange,
    /// A `MobNexusContain`, a mob's members.
    MobNexus,
    /// An `OverlordContain` of no upgrade that makes a transport inside it, as the Overlord's and
    /// the Emperor's battle bunker is.
    Overlord,
    /// A `ParachuteContain`, a parachute.
    Parachute,
    /// A container of no room, which takes no rider.
    NoRoom,
    /// A container that takes no unit that rides, by its kinds.
    NoRider,
    /// A container whose `AllowAlliesInside`, `AllowEnemiesInside` and `AllowNeutralInside` no
    /// relation of the engine's says, or which allows none.
    Relations,
    /// A container whose `AllowInsideKindOf` or `ForbidInsideKindOf` takes a rider otherwise than
    /// the tags of the mode can, or names a kind the import does not read.
    Kinds,
    /// A share past what a share holds, an exit past the game's time, or a heal container's time
    /// to heal of no frame or past the game's time.
    BadNumber,
    /// A payload of an object of no type that rides, or past the container's room: the container
    /// is made empty.
    Payload,
    /// A transport's `HealthRegen%PerSec` of a share or a name the engine does not hold, or of a
    /// transport whose riders hold another modifier of it.
    RiderHeal,
    /// A garrison that encloses no rider, which its riders fire from its station points, here
    /// from its place.
    StationPoints,
    /// A container whose model lacks a bone of its `NumberOfExitPaths` numbered exit paths, which
    /// the original takes at its center: its riders walk out behind it.
    ExitPaths,
}
