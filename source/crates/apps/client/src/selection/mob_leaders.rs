use std::fmt;

use bevy::ecs::query::With;
use bevy::ecs::system::{Query, Res, SystemParam};
use campfire_sim::{EntityIndex, StableId};
use campfire_units::{Leader, SpawnOf};

/// The leaders of the mobs, which a selection takes in place of each of their spawns
/// (02-engine-core.md, A member picks as its leader).
#[derive(SystemParam)]
pub(crate) struct MobLeaders<'w, 's> {
    index: Res<'w, EntityIndex>,
    spawns: Query<'w, 's, &'static SpawnOf>,
    leaders: Query<'w, 's, (), With<Leader>>,
}

impl MobLeaders<'_, '_> {
    /// The leader `unit` is a spawn of; none for a unit of no leader.
    pub(crate) fn led_by(&self, unit: StableId) -> Option<StableId> {
        let spawner = self.spawns.get(self.index.get(unit)?).ok()?.spawner();
        self.leaders
            .contains(self.index.get(spawner)?)
            .then_some(spawner)
    }
}

/// A system param holds borrows of the world, whose queries print nothing of use.
impl fmt::Debug for MobLeaders<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MobLeaders")
    }
}
