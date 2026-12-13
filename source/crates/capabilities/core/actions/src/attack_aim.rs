use campfire_math::Vec3;
use campfire_sim::StableId;
use campfire_values::{Relation, TagSet};
use serde::{Deserialize, Serialize};

/// What a unit's attacks aim at: an enemy unit, a unit a forced order names, which its attacks
/// regard as an enemy whatever its team, or a point of the ground (04-capabilities/combat.md, An
/// attack aims at a unit or at the ground).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackAim {
    Enemy(StableId),
    Forced(StableId),
    Ground(Vec3),
}

impl AttackAim {
    /// What a weapon's filter selects the ground by: a target of no tags regarded as hostile.
    pub const GROUND: (Relation, TagSet) = (Relation::Hostile, TagSet::NONE);

    /// The unit it names; none for the ground.
    pub const fn unit(self) -> Option<StableId> {
        match self {
            Self::Enemy(unit) | Self::Forced(unit) => Some(unit),
            Self::Ground(_) => None,
        }
    }

    /// Whether its point, when it is one, lies within the world's bound, as a restore checks it.
    pub(crate) const fn within_bound(self) -> bool {
        match self {
            Self::Ground(at) => at.within_bound(),
            Self::Enemy(_) | Self::Forced(_) => true,
        }
    }
}
