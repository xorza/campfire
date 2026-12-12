use bevy_ecs::world::World;
use campfire_common::Ticks;
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{SimWorld, StableId};
use campfire_units::{Dead, Lifespan, SpawnAt, Spawner};

/// A change of the match's units a listed effect queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActionsEffect {
    /// A unit a listed `spawn` makes, `at` its place, of the acting unit's team and player, with
    /// a timed life of `life` when it has one.
    Spawn { at: SpawnAt, life: Option<Ticks> },
    /// `unit` leaves the match as the tick ends, with no death, unless it is dead or its life
    /// ends sooner (capture-hack-and-sabotage.md, A sabotage is a cast that spends its unit).
    Remove { unit: StableId },
}

impl Effect for ActionsEffect {
    const KIND: EffectKind = EffectKind::Change;

    // A spawn's unit spawns with the id the call took, and its lifespan of `life` ticks from this
    // one with it, so it spawns whole. A removal is a life that ends with this tick, so the unit
    // leaves as the timed lives do, after every system of the tick read it.
    fn apply(self, world: &mut World, frame: &mut Frame) {
        let now = frame.now();
        match self {
            Self::Spawn { at, life } => {
                match life {
                    Some(life) => Spawner::spawn(world, at, Lifespan::until(now.after(life))),
                    None => Spawner::spawn(world, at, ()),
                };
            }
            Self::Remove { unit } => {
                let Some(entity) = world.entity_of(unit) else {
                    return;
                };
                let ends = now.after(Ticks::new(1));
                let held = world.get::<Lifespan>(entity).map(|life| life.ends());
                if world.get::<Dead>(entity).is_some() || held.is_some_and(|held| held <= ends) {
                    return;
                }
                world.entity_mut(entity).insert(Lifespan::until(ends));
            }
        }
    }
}
