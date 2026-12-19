use bevy_ecs::world::World;
use campfire_common::Ticks;
use campfire_declarations::ById;
use campfire_math::{Num, Vec3};
use campfire_navigation::FlightData;
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{SimTick, StableId};
use campfire_units::{MapBook, MoveStep, OpenCellRun, PlayArea};
use campfire_values::{Allegiance, UnitType};

use crate::formation_data::FormationData;
use crate::run::{Run, RunDelivery};
use crate::run_course::{Laid, RunCourse};
use crate::run_dive::{DivePlan, RunDive};
use crate::run_drops::RunDrops;
use crate::run_edge::RunEdge;
use crate::run_entries::{RunEntries, RunEntry};
use crate::run_open_data::RunOpen;
use crate::run_orbit::{OrbitPlan, RunOrbit};

/// A change to the match's aircraft that a call queued.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AirfieldsEffect {
    /// A run of `unit_type`, from the play area's `edge`, `lead` meters back in `formation`, for
    /// `side`, from the acting unit's place `source` toward `target`, of `drops`, `dive` and
    /// `orbit`, each aircraft with its draw in the formation's order, `target` first moved to
    /// `open` ground, if any (04-capabilities/airfields.md, A run is an effect of airfields;
    /// 04-capabilities/airfields.md, A run's aim may move to open ground).
    Run {
        unit_type: UnitType,
        edge: RunEdge,
        lead: Num,
        formation: FormationData,
        side: Allegiance,
        source: Vec3,
        target: Vec3,
        drops: Option<RunDrops>,
        dive: Option<DivePlan>,
        orbit: Option<OrbitPlan>,
        draws: Vec<RunDraw>,
        open: Option<RunOpen>,
    },
}

/// What a run's call took and drew for an aircraft: the stable id it spawns with, taken as the
/// call runs so that its commit counts it, the ticks it waits, and how far off its target its
/// drops land on the ground plane, as `DeliverPayloadNugget` draws each transport's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RunDraw {
    pub(crate) id: StableId,
    pub(crate) wait: Ticks,
    pub(crate) scatter: [Num; 2],
}

impl Effect for AirfieldsEffect {
    const KIND: EffectKind = EffectKind::Change;

    /// Lays a run's aircraft over the map, each at its flight's height and at its top speed, as
    /// entries due the tick after the call's, its wait later, and as many more as its flight takes
    /// from its start to the bounds, so each enters where it would be, whatever stage the call ran
    /// in (04-capabilities/airfields.md, A run's aircraft enter the bounds as their flight would;
    /// 04-capabilities/airfields.md, A run may wait). Each flies to the target plus its offset in
    /// the formation, and drops at the target plus its offset times `1 − converge` plus its
    /// scatter, both held to the map's bounds (04-capabilities/airfields.md, A formation is a V
    /// behind its lead); each dives at where it drops, and orbits the target.
    fn apply(self, world: &mut World, _: &mut Frame) {
        let Self::Run {
            unit_type,
            edge,
            lead,
            formation,
            side,
            source,
            target,
            drops,
            dive,
            orbit,
            draws,
            open,
        } = self;
        let target = open.map_or(target, |open| {
            OpenCellRun::kept_within(world, open.unit_type, target, open.within)
        });
        let bounds = world.resource::<MapBook>().bounds;
        let play = PlayArea::of_match(world);
        let steps = world.resource::<ById<UnitType, MoveStep>>();
        let course = RunCourse {
            lead,
            formation,
            edge: edge.point(play, [source.x, source.z], [target.x, target.z]),
            target: [target.x, target.z],
            bounds,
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
        let off = Num::ONE - formation.converge;
        for Laid {
            index,
            offset,
            at,
            facing,
            ticks,
        } in laid
        {
            let draw = draws[usize::from(index)];
            let place = |[x, z]: [Num; 2]| {
                let [x, z] = bounds.clamp_ground([target.x + x, target.z + z]);
                Vec3::new(x, target.y, z)
            };
            let landing = place([0, 1].map(|axis| offset[axis] * off + draw.scatter[axis]));
            let delivery = drops.map(|drops| RunDelivery::new(drops, landing, place(offset)));
            let entry = RunEntry {
                due: now.after(Ticks::new(ticks + 1 + draw.wait.get())),
                id: draw.id,
                unit_type,
                side,
                at: Vec3::new(at[0], height, at[1]),
                facing,
                run: Run {
                    delivery,
                    dive: dive.map(|plan| RunDive::new(plan, landing)),
                    orbit: orbit.map(|plan| RunOrbit::new(plan, target)),
                },
            };
            world.resource_mut::<RunEntries>().push(&entry);
        }
    }
}
