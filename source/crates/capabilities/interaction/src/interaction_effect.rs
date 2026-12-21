use bevy_ecs::world::World;
use campfire_names::Filter;
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{EntityIndex, StableId};
use campfire_values::{Allegiance, UnitType};

use crate::containers::Containers;
use crate::riders::Riders;

/// A change of interaction a call queued, from its acting unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InteractionEffect {
    /// The acting unit, a rider whose entry resolved, enters `container` when the container
    /// takes it (04-capabilities/interaction.md, An entry is an action of the container's).
    Enter { container: StableId },
    /// Up to `count` of the riders of `container` that `riders` selects die as they come out
    /// (04-capabilities/interaction.md, A hit may clear a container).
    Clear {
        container: StableId,
        count: u32,
        riders: Filter,
    },
    /// `unit` takes `side`, unless it holds it or is a container that takes its riders' side
    /// (04-capabilities/interaction.md, A capture is an effect).
    Capture { unit: StableId, side: Allegiance },
    /// The rider `rider` of `unit_type` spawns inside `container`, a unit the call spawned
    /// before it (04-capabilities/interaction.md, A script spawns a rider inside).
    SpawnRider {
        container: StableId,
        rider: StableId,
        unit_type: UnitType,
    },
}

impl Effect for InteractionEffect {
    const KIND: EffectKind = EffectKind::Change;

    fn apply(self, world: &mut World, frame: &mut Frame) {
        match self {
            Self::Enter { container } => {
                let rider = frame
                    .running()
                    .acting()
                    .expect("an entry's resolve runs for its rider");
                let index = world.resource::<EntityIndex>();
                if let (Some(rider), Some(container)) = (index.get(rider), index.get(container)) {
                    Riders::enter(world, rider, container);
                }
            }
            Self::Clear {
                container,
                count,
                riders,
            } => {
                let container = world.resource::<EntityIndex>().get(container);
                if let Some(container) = container {
                    Containers::clear(world, container, count, riders);
                }
            }
            Self::Capture { unit, side } => {
                if let Some(unit) = world.resource::<EntityIndex>().get(unit) {
                    Containers::capture(world, unit, side);
                }
            }
            Self::SpawnRider {
                container,
                rider,
                unit_type,
            } => Containers::spawn_rider(world, container, unit_type, rider),
        }
    }
}
