use std::mem;

use bevy_ecs::resource::Resource;
use bevy_ecs::system::ResMut;
use bevy_ecs::world::World;
use campfire_actions::ActionTarget;
use campfire_sim::{SimResource, StableId};
use campfire_values::ActionId;
use serde::{Deserialize, Serialize};

/// The casts the mode's scripts gave that the next Hit stage runs, in the order given
/// (04-capabilities/actions.md, A script may cast at once): `MOST` at the most. State, as a cast a
/// mode's timer gives waits from one tick to the next.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ScriptedCasts(Vec<ScriptedCast>);

/// A cast of the action `action` the unit `caster` holds, at `target`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ScriptedCast {
    pub(crate) caster: StableId,
    pub(crate) action: ActionId,
    pub(crate) target: ActionTarget,
}

/// `ScriptedCasts` took no cast, as it held its most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScriptedCastsFull;

impl ScriptedCasts {
    /// The most casts it holds: a Hit stage runs each of them.
    const MOST: usize = 1024;

    /// Takes `cast` after the others; an error, and no cast, when it holds its most.
    pub(crate) fn push(&mut self, cast: ScriptedCast) -> Result<(), ScriptedCastsFull> {
        if self.0.len() >= Self::MOST {
            return Err(ScriptedCastsFull);
        }
        self.0.push(cast);
        Ok(())
    }

    /// Gives `run` the casts, when it holds any, and empties it.
    pub(crate) fn drain(world: &mut World, run: impl FnOnce(&mut World, &[ScriptedCast])) {
        if world.resource::<Self>().0.is_empty() {
            return;
        }
        let casts = mem::take(&mut world.resource_mut::<Self>().0);
        run(world, &casts);
        let mut held = world.resource_mut::<Self>();
        debug_assert!(held.0.is_empty(), "no cast comes while the casts run");
        held.0 = casts;
        held.0.clear();
    }

    /// Drops the casts, in a match that computes the state but runs no scripts; a client holds
    /// none.
    pub(crate) fn clear(casts: Option<ResMut<'_, Self>>) {
        if let Some(mut casts) = casts.filter(|casts| !casts.0.is_empty()) {
            casts.0.clear();
        }
    }
}

impl SimResource for ScriptedCasts {
    const NAME: &'static str = "abilities.scripted_casts";

    // At most `MOST` casts, each at a target within the world's bound.
    fn check(&self, _: &World) -> bool {
        self.0.len() <= Self::MOST && self.0.iter().all(|cast| cast.target.within_bound())
    }
}

#[cfg(test)]
mod tests {
    use campfire_math::{Num, Vec3};
    use campfire_sim::IdAllocator;

    use super::*;

    #[test]
    fn a_queue_past_its_most_takes_no_cast_and_a_restore_refuses_it_or_a_target_past_the_bound() {
        let mut casts = ScriptedCasts::default();
        let cast = ScriptedCast {
            caster: IdAllocator::default().allocate(),
            action: ActionId::new(0),
            target: ActionTarget::None,
        };
        for _ in 0..ScriptedCasts::MOST {
            assert_eq!(casts.push(cast), Ok(()));
        }
        assert_eq!(casts.push(cast), Err(ScriptedCastsFull));
        assert_eq!(casts.0.len(), 1024);
        assert!(casts.check(&World::new()));
        casts.0.push(cast);
        assert!(!casts.check(&World::new()));
        let past = Vec3::new(Vec3::BOUND + Num::ONE, Num::ZERO, Num::ZERO);
        let target = ActionTarget::Point(past);
        assert!(!ScriptedCasts(vec![ScriptedCast { target, ..cast }]).check(&World::new()));
    }
}
