use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{Replication, SentOnChange};
use campfire_units::UnitEntity;
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::pulses::Pulses;

/// The last shot of each defense of its unit's type, in its type's order, none before its first,
/// which its clients see a shot in as it changes, as they see a slot's in the rise of its ready
/// tick, and draw its look from (projectiles-that-can-be-shot.md, A beam is a look of its shot).
/// It comes with the spawn of a unit of a type of defenses, and the defenses' fire alone writes
/// it.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DefenseShots(Box<[Option<DefenseShot>]>);

/// A defense's shot: the tick it fired in, and the unit it struck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefenseShot {
    pub tick: Tick,
    pub target: StableId,
}

impl DefenseShots {
    /// The shots of a unit of `defenses` defenses, one at the least, none fired.
    pub fn new(defenses: usize) -> Self {
        assert!(defenses > 0, "a unit of defense shots has a defense");
        Self(vec![None; defenses].into_boxed_slice())
    }

    /// Each defense's last shot, in its type's order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = Option<DefenseShot>> + '_ {
        self.0.iter().copied()
    }

    /// Holds `shot` as the last of its type's defense at `defense`, among its defenses.
    pub(crate) fn fired(&mut self, defense: usize, shot: DefenseShot) {
        self.0[defense] = Some(shot);
    }
}

impl SimComponent for DefenseShots {
    const NAME: &'static str = "combat.defense_shots";
    type Host = UnitEntity;

    // A unit's shots are its type's defenses', one each; its decode keeps each tick within the
    // limit.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let pulses = world.get::<UnitType>(entity).and_then(|&unit_type| {
            world
                .get_resource::<ById<UnitType, Pulses>>()?
                .get(unit_type)
        });
        pulses.is_some_and(|pulses| pulses.defenses().count() == self.0.len())
    }
}

impl Replication for DefenseShots {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnChange;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use super::*;

    impl DefenseShots {
        /// Holds `shot` as the last of its defense at `defense`, as a test of what reads the
        /// shots fires one.
        pub fn fire(&mut self, defense: usize, shot: DefenseShot) {
            self.fired(defense, shot);
        }
    }
}
