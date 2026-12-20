use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_math::{Num, Rounding, Vec3};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_units::UnitEntity;
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::rail::rail_line::RailLine;
use crate::rail::railcar_spec::RailcarSpec;

/// How a railcar runs: how far its front lies along its rail, in meters, how far it goes in a
/// tick, and what drives it. Public, as a client hears from it an engine run, wait and whistle and
/// its car's wheels pass its rail's points (04-capabilities/navigation.md, A railcar's run is
/// public).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RailRun {
    pub front: Num,
    pub step: Num,
    pub drive: RailDrive,
}

/// What drives a railcar: the car ahead of it; its engine, which speeds up to its top speed, slows
/// to a stop or waits at one until its tick; or nothing, as it coasts to a stand, its car ahead
/// gone (04-capabilities/navigation.md, A railcar that loses the one ahead coasts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RailDrive {
    Pulled,
    Accelerates,
    Brakes,
    Waits(Tick),
    Coasts,
}

impl RailRun {
    /// The run of a railcar placed with its front at `front`, that stands: an engine that starts,
    /// or a car the one ahead pulls.
    pub const fn placed(front: Num, engine: bool) -> Self {
        Self {
            front,
            step: Num::ZERO,
            drive: if engine {
                RailDrive::Accelerates
            } else {
                RailDrive::Pulled
            },
        }
    }

    /// The run of a car of `spec` a tick on that nothing ahead of it pulls, on `line`, the tick
    /// starting at `now`: its step as its engine, or its friction, changes it, and its front that
    /// far on; its engine brakes from the next tick once its rear passes a stop. One that waited
    /// its wait leaves while `leaves` says so.
    #[must_use]
    pub(crate) fn driven(
        self,
        spec: &RailcarSpec,
        line: &RailLine,
        (now, leaves): (Tick, bool),
    ) -> Self {
        let slowed = |share: Num| {
            let step = self
                .step
                .checked_mul(Num::ONE - share, Rounding::NearestEven);
            let step = step.expect("a share of a step fits");
            (step >= spec.rest).then_some(step)
        };
        let (step, drive) = match (self.drive, &spec.engine) {
            (RailDrive::Accelerates, Some(engine)) => {
                let step = self.step + engine.gain;
                let step = step.saturating_mul(Num::ONE + engine.growth, Rounding::NearestEven);
                (step.min(engine.top), RailDrive::Accelerates)
            }
            (RailDrive::Brakes, Some(engine)) => match slowed(engine.braking) {
                Some(step) => (step, RailDrive::Brakes),
                None => (Num::ZERO, RailDrive::Waits(now.after(engine.wait))),
            },
            (RailDrive::Waits(until), Some(engine)) => {
                if now >= until && leaves {
                    (engine.start, RailDrive::Accelerates)
                } else {
                    (Num::ZERO, self.drive)
                }
            }
            (_, _) => (
                slowed(spec.friction).unwrap_or(Num::ZERO),
                RailDrive::Coasts,
            ),
        };
        let front = self.front + step;
        let [before, after] = [self.front, front].map(|front| front - spec.length);
        let drive = if spec.engine.is_some()
            && drive != RailDrive::Coasts
            && line.stops_between(before, after)
        {
            RailDrive::Brakes
        } else {
            drive
        };
        Self {
            front: line.wrapped(front),
            step,
            drive,
        }
    }
}

impl SimComponent for RailRun {
    const NAME: &'static str = "navigation.rail_run";
    type Host = UnitEntity;

    // Its numbers stay within what its line and its engine take them to, so no sum of them leaves
    // the numbers' range; an engine alone drives.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let specs = world.resource::<ById<UnitType, RailcarSpec>>();
        let spec = world.get::<UnitType>(entity);
        let spec = spec.and_then(|&unit_type| specs.get(unit_type));
        let drives = match self.drive {
            RailDrive::Pulled | RailDrive::Coasts => true,
            RailDrive::Accelerates | RailDrive::Brakes | RailDrive::Waits(_) => {
                spec.is_some_and(|spec| spec.engine.is_some())
            }
        };
        let farthest = RailLine::LONGEST * 2;
        drives
            && (-farthest..=farthest).contains(&self.front)
            && (Num::ZERO..=Vec3::BOUND).contains(&self.step)
    }
}

impl Replication for RailRun {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnChange;
}
