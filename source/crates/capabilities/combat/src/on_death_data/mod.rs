use serde::{Deserialize, Serialize};

use crate::death_way_data::DeathWayData;

/// What becomes of a unit when it dies, as its unit type's data says: `stay`, `despawn` or
/// `{ ways = [...] }`, the ways its death may take, each kept for its time
/// (04-capabilities/combat.md, A death takes a way of its type).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "OnDeathFile", into = "OnDeathFile")]
pub enum OnDeathData {
    /// It stays, dead, for the mode to respawn, as avatars do.
    Stay,
    /// It despawns, as creeps and towers do.
    #[default]
    Despawn,
    /// It takes one of its ways, which keeps it dead for its time, then despawns, so every client
    /// draws its death, as Zero Hour's `SlowDeathBehavior` keeps its object for its
    /// `DestructionDelay`; a death no way takes despawns (04-capabilities/combat.md, A death
    /// keeps its unit for its animation).
    Ways(Vec<DeathWayData>),
}

/// An `OnDeathData` as a file writes it: by its name, or as its ways.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum OnDeathFile {
    Named(NamedDeath),
    Ways(WaysFile),
}

/// The deaths a file names.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum NamedDeath {
    Stay,
    Despawn,
}

/// The ways a file lists.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WaysFile {
    ways: Vec<DeathWayData>,
}

impl From<OnDeathFile> for OnDeathData {
    fn from(file: OnDeathFile) -> Self {
        match file {
            OnDeathFile::Named(NamedDeath::Stay) => Self::Stay,
            OnDeathFile::Named(NamedDeath::Despawn) => Self::Despawn,
            OnDeathFile::Ways(WaysFile { ways }) => Self::Ways(ways),
        }
    }
}

impl From<OnDeathData> for OnDeathFile {
    fn from(death: OnDeathData) -> Self {
        match death {
            OnDeathData::Stay => Self::Named(NamedDeath::Stay),
            OnDeathData::Despawn => Self::Named(NamedDeath::Despawn),
            OnDeathData::Ways(ways) => Self::Ways(WaysFile { ways }),
        }
    }
}

#[cfg(test)]
mod tests;
