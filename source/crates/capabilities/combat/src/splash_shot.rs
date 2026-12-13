use bevy_ecs::world::World;
use campfire_actions::ShotDamage;
use campfire_geometry::Shape;
use campfire_math::{Num, Vec3};
use campfire_sim::StableId;
use campfire_values::{Allegiance, Hit, UnitType};
use serde::{Deserialize, Serialize};

use crate::damage::{Damage, DamageCause};

/// A splash that goes off: its attacker, the attacker's allegiance as it struck, the damage its
/// shot carries, the position it goes off about, a projectile's end, the place a hit of no
/// projectile struck or its attacker's, the shape there whose edge its rings count from, a point
/// but for a detonation past its host's body, and the attacker's type, whose allies of it a
/// splash that spares its kin spares, none for one that spares none (04-capabilities/combat.md,
/// An attack may splash; 04-capabilities/combat.md, A splash may spare its kin;
/// 04-capabilities/actions.md, A booby trap goes off as its building is used).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SplashShot {
    pub(crate) source: StableId,
    pub(crate) allegiance: Allegiance,
    pub(crate) damage: ShotDamage,
    pub(crate) position: Vec3,
    pub(crate) shape: Shape,
    pub(crate) kin: Option<UnitType>,
}

impl SplashShot {
    /// Its damage of `amount` to `target`, reached by `hit`.
    pub(crate) const fn damage(&self, target: StableId, amount: Num, hit: Option<Hit>) -> Damage {
        let shot = self.damage;
        Damage {
            source: Some(self.source),
            target,
            amount,
            kind: shot.kind,
            cause: DamageCause::Attack {
                roll: shot.roll,
                rank: shot.rank,
                allegiance: self.allegiance,
            },
            action: Some(shot.action),
            depth: 0,
            hit,
        }
    }

    /// Whether a restored splash holds what its damage needs, as `Damage::is_known` checks it.
    pub(crate) fn is_known(&self, world: &World) -> bool {
        let shot = self.damage;
        self.damage(self.source, shot.amount, None).is_known(world)
    }
}
