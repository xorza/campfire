use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_math::{Num, Vec3};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentPredicted};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::bodies::facing::Facing;
use crate::kind::unit_entity::UnitEntity;

/// Where a shot at a unit aims while shots at it miss, its meters along its facing, behind it below
/// 0, none while they aim at it, as Zero Hour's jet gives its `getSneakyTargetingOffset`: a
/// contract the capability that flies it writes, and combat, which aims at it, and projectiles,
/// which pass it, read (04-capabilities/combat.md, A shot at an attacking jet aims behind it).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AimOffset(Option<Num>);

impl AimOffset {
    /// Shots aim at the unit.
    pub const NONE: Self = Self(None);

    /// Shots aim `meters` along the unit's facing, within the world's bound either way.
    pub fn along(meters: Num) -> Self {
        assert!(Self::holds(meters), "a shot aims within the world");
        Self(Some(meters))
    }

    /// Whether `meters` along a unit's facing lie within the world's bound either way: a number of
    /// any bits, as a snapshot's may be, `MIN` among them.
    pub fn holds(meters: Num) -> bool {
        -Vec3::BOUND <= meters && meters <= Vec3::BOUND
    }

    /// Whether shots at the unit miss it.
    pub const fn misses(self) -> bool {
        self.0.is_some()
    }

    /// The point a shot at the unit, standing at `at` facing `facing`, aims at: its meters along
    /// its facing, at its height; none while shots aim at the unit.
    pub fn aim(self, at: Vec3, facing: Facing) -> Option<Vec3> {
        let along = self.0?;
        let [x, z] = facing.way();
        Some(Vec3::new(at.x + x * along, at.y, at.z + z * along))
    }
}

impl SimComponent for AimOffset {
    const NAME: &'static str = "units.aim_offset";
    type Host = UnitEntity;

    fn check(&self, _: &World, _: Entity) -> bool {
        self.0.is_none_or(Self::holds)
    }
}

impl Replication for AimOffset {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_aims_its_meters_along_its_units_facing() {
        // Facing +x, 20 m behind (30, 5, 10) is (10, 5, 10); facing 90°, along −z, it is
        // (30, 5, 30); 20 m ahead facing +x is (50, 5, 10); a unit shots aim at gives no point.
        let at = Vec3::new(Num::int(30), Num::int(5), Num::int(10));
        let behind = AimOffset::along(Num::int(-20));
        assert_eq!(
            behind.aim(at, Facing::of(Num::ZERO)),
            Some(Vec3::new(Num::int(10), Num::int(5), Num::int(10)))
        );
        assert_eq!(
            behind.aim(at, Facing::of(Num::int(90))),
            Some(Vec3::new(Num::int(30), Num::int(5), Num::int(30)))
        );
        assert_eq!(
            AimOffset::along(Num::int(20)).aim(at, Facing::of(Num::ZERO)),
            Some(Vec3::new(Num::int(50), Num::int(5), Num::int(10)))
        );
        assert_eq!(AimOffset::NONE.aim(at, Facing::of(Num::ZERO)), None);
        // A shot at a unit of no offset along its facing still misses it, at its point.
        assert_eq!(
            AimOffset::along(Num::ZERO).aim(at, Facing::of(Num::ZERO)),
            Some(at)
        );
        assert!(behind.misses() && !AimOffset::NONE.misses());
    }
}
