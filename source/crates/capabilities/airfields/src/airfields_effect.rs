use bevy_ecs::world::World;
use campfire_common::Ticks;
use campfire_declarations::ById;
use campfire_math::{Num, Vec3};
use campfire_navigation::FlightData;
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::SimTick;
use campfire_units::{MapBook, MoveStep};
use campfire_values::{Allegiance, UnitType};

use crate::formation_data::FormationData;
use crate::run_course::{Laid, RunCourse};
use crate::run_entries::{RunEntries, RunEntry};

/// A change to the match's aircraft that a call queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AirfieldsEffect {
    /// A run of `unit_type`, `lead` meters back in `formation`, for `side`, from the acting
    /// unit's place `source` toward `target` (strikes-from-the-air.md, A run is an effect of
    /// airfields).
    Run {
        unit_type: UnitType,
        lead: Num,
        formation: FormationData,
        side: Allegiance,
        source: Vec3,
        target: Vec3,
    },
}

impl Effect for AirfieldsEffect {
    const KIND: EffectKind = EffectKind::Change;

    /// Lays a run's aircraft over the map, each at its flight's height and at its top speed, as
    /// entries due the tick after the call's, and as many more as its flight takes from its
    /// start to the bounds, so each enters where it would be, whatever stage the call ran in
    /// (strikes-from-the-air.md, A run flies straight and leaves past the map's bounds).
    fn apply(self, world: &mut World, frame: &mut Frame) {
        let Self::Run {
            unit_type,
            lead,
            formation,
            side,
            source,
            target,
        } = self;
        let map = world.resource::<MapBook>();
        let steps = world.resource::<ById<UnitType, MoveStep>>();
        let course = RunCourse {
            lead,
            formation,
            source: [source.x, source.z],
            target: [target.x, target.z],
            play: map.play,
            bounds: map.bounds,
            step: steps.get(unit_type).map_or(Num::ZERO, |step| step.get()),
        };
        let height = world
            .resource::<ById<UnitType, FlightData>>()
            .get(unit_type)
            .expect("a run's type flies, as its rule holds")
            .height();
        let now = world.resource::<SimTick>().start();
        let mut laid = Vec::new();
        course.lay(|aircraft| laid.push(aircraft));
        for Laid { at, facing, ticks } in laid {
            let entry = RunEntry {
                due: now.after(Ticks::new(ticks + 1)),
                id: frame.take_id(),
                unit_type,
                side,
                at: Vec3::new(at[0], height, at[1]),
                facing,
            };
            world.resource_mut::<RunEntries>().push(entry);
        }
    }
}
