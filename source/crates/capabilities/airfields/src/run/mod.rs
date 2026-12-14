use std::cmp::Ordering;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_math::Vec3;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::run_dive::RunDive;
use crate::run_drops::RunDrops;
use crate::run_end::RunEnd;
use crate::run_orbit::{OrbitPhase, RunOrbit};

/// An aircraft of a run: its delivery while it has one, none once it flies off for good, as it
/// leaves the match with no death past the map's bounds (04-capabilities/airfields.md, A run flies
/// straight and leaves past the map's bounds), its dive, of a run that dives, which goes on
/// whatever its delivery does (04-capabilities/airfields.md, A run may dive and strafe), and its
/// orbit while it circles (04-capabilities/airfields.md, A run may orbit).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub(crate) delivery: Option<RunDelivery>,
    pub(crate) dive: Option<RunDive>,
    pub(crate) orbit: Option<RunOrbit>,
}

/// An aircraft's drops: their spec, the `target` they land at and the `aim` it flies to, how it
/// stands, where it stood at its last test of reach, the drops `left` and the new approaches
/// `tried`, as Zero Hour's `DeliverPayloadAIUpdate` keeps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RunDelivery {
    pub(crate) drops: RunDrops,
    pub(crate) target: Vec3,
    pub(crate) aim: Vec3,
    pub(crate) phase: RunPhase,
    pub(crate) last: Option<Vec3>,
    pub(crate) left: u32,
    pub(crate) tried: u32,
}

/// Where an aircraft stands in its delivery, as Zero Hour's `DeliverPayloadStateMachine` runs its
/// approach, its delivery and its new approach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum RunPhase {
    /// It flies toward its aim, testing its reach each tick, until it arrives.
    Approach,
    /// Its doors open, it drops at `next` while in reach.
    Delivering { next: Tick },
    /// It flies ahead, far enough to turn, before it approaches again.
    Turning,
}

/// What an aircraft's delivery does in a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunStep {
    /// Nothing it acts on.
    Holds,
    /// It came within reach: it flies on along its heading as it delivers.
    Delivers,
    /// It drops, its delivery's action cast at its target.
    Drops,
    /// It fell out of reach with drops left: it flies to `ahead`, far enough to turn.
    Turns { ahead: Vec3 },
    /// It came far enough to turn: it flies to its aim again.
    Returns,
    /// Its drops are done, or it gave up on them: it goes as its drops end.
    Ends(RunEnd),
}

impl RunDelivery {
    /// The delivery of `drops` at `target`, flying to `aim`, approaching.
    pub(crate) const fn new(drops: RunDrops, target: Vec3, aim: Vec3) -> Self {
        Self {
            drops,
            target,
            aim,
            phase: RunPhase::Approach,
            last: None,
            left: drops.count,
            tried: 0,
        }
    }

    /// Steps the delivery in tick `now` for its aircraft at `at`, which has `arrived` where it
    /// flew, with `ahead` the point ahead of it far enough to turn, none for one that cannot.
    /// Approaching, it delivers once within reach, and approaches again once it arrives short of
    /// it, as `ApproachState` fails as its move ends; delivering, at each drop's tick it ends with
    /// none left, approaches again once out of reach, and else drops; turning, it returns once it
    /// arrives. A new approach past its tries, or one it cannot turn for, ends it, as
    /// `ConsiderNewApproachState` heads off past `MaxAttempts`.
    pub(crate) fn step(
        &mut self,
        now: Tick,
        at: Vec3,
        arrived: bool,
        ahead: impl FnOnce() -> Option<Vec3>,
    ) -> RunStep {
        match self.phase {
            RunPhase::Approach => {
                if self.reaches(at) {
                    self.phase = RunPhase::Delivering {
                        next: now.after(self.drops.door),
                    };
                    return RunStep::Delivers;
                }
                if arrived {
                    return self.again(ahead);
                }
                RunStep::Holds
            }
            RunPhase::Delivering { next } => {
                if next > now {
                    return RunStep::Holds;
                }
                if self.left == 0 {
                    return RunStep::Ends(self.drops.ends);
                }
                if !self.reaches(at) {
                    return self.again(ahead);
                }
                self.left -= 1;
                self.phase = RunPhase::Delivering {
                    next: now.after(self.drops.every),
                };
                RunStep::Drops
            }
            RunPhase::Turning if arrived => {
                self.phase = RunPhase::Approach;
                RunStep::Returns
            }
            RunPhase::Turning => RunStep::Holds,
        }
    }

    /// Counts a new approach: it turns for `ahead` within its tries, and else, or for none, ends.
    fn again(&mut self, ahead: impl FnOnce() -> Option<Vec3>) -> RunStep {
        self.tried += 1;
        let ahead = (self.tried <= self.drops.tries).then(ahead).flatten();
        match ahead {
            Some(ahead) => {
                self.phase = RunPhase::Turning;
                RunStep::Turns { ahead }
            }
            None => RunStep::Ends(self.drops.ends),
        }
    }

    /// Whether `at` lies within reach of the target on the ground plane, strictly, its reach
    /// grown by `early` while it closes in from its place at the last test, as
    /// `isCloseEnoughToTarget` admits a transport inbound early; the test keeps `at` for the next.
    fn reaches(&mut self, at: Vec3) -> bool {
        let target = self.target.ground();
        let square = |at: Vec3| at.ground().ground_offset(target).length_squared_bits();
        let inbound = self.last.is_some_and(|last| square(last) > square(at));
        self.last = Some(at);
        let reach = if inbound {
            self.drops.reach + self.drops.early
        } else {
            self.drops.reach
        };
        at.ground().distance_order(target, reach) == Ordering::Less
    }
}

impl Run {
    /// The tick its aircraft circles until, once it circles its target; none before it, and for a
    /// run that does not orbit (04-capabilities/airfields.md, A run may orbit).
    pub fn circles_until(&self) -> Option<Tick> {
        let orbit = self.orbit?;
        match orbit.phase {
            OrbitPhase::Inserting => None,
            OrbitPhase::Orbiting(firing) => Some(firing.until),
        }
    }
}

impl SimComponent for Run {
    const NAME: &'static str = "airfields.run";
    type Host = UnitEntity;

    /// Its delivery's places lie within the world's bound, its drops left within its count and
    /// its new approaches within its tries, one past them as it gives up; its dive's target lies
    /// within the bound, and its start past its end; its orbit holds.
    fn check(&self, _: &World, _: Entity) -> bool {
        let delivery = self.delivery.is_none_or(|delivery| {
            let places = [Some(delivery.target), Some(delivery.aim), delivery.last];
            places.into_iter().flatten().all(Vec3::within_bound)
                && delivery.left <= delivery.drops.count
                && delivery.tried <= delivery.drops.tries.saturating_add(1)
        });
        let dive = self
            .dive
            .is_none_or(|dive| dive.target.within_bound() && dive.plan.end < dive.plan.start);
        delivery && dive && self.orbit.is_none_or(|orbit| orbit.holds())
    }
}

impl Replication for Run {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}

#[cfg(test)]
mod tests;
