use bevy_ecs::entity::Entity;
use bevy_ecs::resource::Resource;
use campfire_declarations::{Role, Scratch};

use crate::bodies::facing::Facing;

/// The ways the units asked to face this tick turn toward, after the stage that acts, each by its
/// turn step and about its type's pivot (04-capabilities/combat.md, An attacker turns to aim about
/// its pivot), as an attack asks its attacker to face its target. At most one a unit a capability
/// asks for a tick; not state: none is left as the tick's acts end.
#[derive(Resource, Debug, Default)]
pub struct FaceGoals(Vec<FaceGoal>);

/// A unit asked to face `way`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FaceGoal {
    pub(crate) unit: Entity,
    pub(crate) way: Facing,
}

impl FaceGoals {
    /// Asks `unit` to turn toward `way` this tick.
    pub fn ask(&mut self, unit: Entity, way: Facing) {
        self.0.push(FaceGoal { unit, way });
    }

    /// The goals asked, by unit, out of the list; a unit asked twice in one tick breaks the
    /// askers' contract, as the pass would turn it twice.
    pub(crate) fn drain(&mut self) -> impl Iterator<Item = FaceGoal> {
        self.0.sort_unstable_by_key(|goal| goal.unit);
        let twice = self.0.windows(2).find(|pair| pair[0].unit == pair[1].unit);
        if let Some(pair) = twice {
            panic!("unit {} is asked to face twice in one tick", pair[0].unit);
        }
        self.0.drain(..)
    }
}

impl Scratch for FaceGoals {
    fn installed(_: &Role) -> Option<Self> {
        Some(Self::default())
    }

    fn is_clear(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests;
