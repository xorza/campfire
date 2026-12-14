use bevy_ecs::world::World;
use campfire_actions::ShotDamage;
use campfire_deliveries::AttackShot;
use campfire_math::Vec3;
use campfire_script::ScriptsWorld;
use campfire_sim::StableId;
use campfire_units::Due;
use campfire_values::Allegiance;
use serde::{Deserialize, Serialize};

/// The end of a shot of no projectile, where it strikes: its attacker's, of `allegiance` as it
/// fired, with its `damage`, at `at`, as a projectile's shot ends where it lands
/// (04-capabilities/combat.md, A weapon's end may run a list).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ShotEnd {
    pub(crate) source: StableId,
    pub(crate) allegiance: Allegiance,
    pub(crate) damage: ShotDamage,
    pub(crate) at: Vec3,
}

impl ShotEnd {
    /// Runs the `on_end` list of the weapon of each shot that ended this tick, in the order each
    /// ended, at its point, as `AttackShot::end` runs a projectile's, before the tick's damage.
    pub(crate) fn run(world: &mut World) {
        let ends = world.resource_mut::<Due<Self>>().take();
        if !ends.is_empty() {
            world.script_batch(|batch| {
                for end in &ends {
                    let shot = AttackShot {
                        source: end.source,
                        allegiance: end.allegiance,
                        damage: end.damage,
                    };
                    shot.end(batch, end.at, None);
                }
            });
        }
        world.resource_mut::<Due<Self>>().give_back(ends);
    }
}
