use std::cmp::Ordering;

use campfire_common::{Tick, Ticks};
use campfire_math::{Num, Rounding, Vec3};
use campfire_values::{ActionId, Rank};
use serde::{Deserialize, Serialize};

/// An aircraft's dive: its plan, the `target` it dives at, and how it stands, as Zero Hour's
/// `DeliverPayloadAIUpdate` keeps its `m_diveState` (04-capabilities/airfields.md, A run may dive
/// and strafe).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RunDive {
    pub(crate) plan: DivePlan,
    pub(crate) target: Vec3,
    pub(crate) phase: DivePhase,
}

/// A run's dive as its call fixed it: from `start` meters of its target on the ground plane to
/// `end` in the world, `start` past `end`, and its strafe, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DivePlan {
    pub(crate) start: Num,
    pub(crate) end: Num,
    pub(crate) strafe: Option<RunStrafe>,
}

/// A dive's strafe as its call fixed it: `action` cast at `rank` every `every` as it dives, at a
/// point up to `length` meters along its heading from its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RunStrafe {
    pub(crate) action: ActionId,
    pub(crate) rank: Rank,
    pub(crate) every: Ticks,
    pub(crate) length: Num,
}

/// Where an aircraft stands in its dive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum DivePhase {
    /// It flies at its height until it comes within the dive's start.
    Before,
    /// It dives, its next strafe due at `next`.
    Diving { next: Tick },
    /// Its dive is done.
    After,
}

/// What a dive does in a tick: whether it starts or ends, and the point it strafes, at its
/// target's height, if it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DiveStep {
    pub(crate) turn: Option<DiveTurn>,
    pub(crate) strafe: Option<Vec3>,
}

/// A dive's start or its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiveTurn {
    Starts,
    Ends,
}

impl DiveStep {
    /// A tick it does nothing in.
    pub(crate) const HOLDS: Self = Self {
        turn: None,
        strafe: None,
    };
}

impl RunDive {
    /// The dive of `plan` at `target`, before it starts.
    pub(crate) const fn new(plan: DivePlan, target: Vec3) -> Self {
        Self {
            plan,
            target,
            phase: DivePhase::Before,
        }
    }

    /// Steps the dive in tick `now` for its aircraft at `at`, heading `way` on the ground plane.
    /// Before it, it starts once within its start of its target on the ground plane, as
    /// `DIVESTATE_PREDIVE` tests `FROM_CENTER_2D`, its first strafe due the next tick, as the
    /// original fires from its next update. Diving, it ends once within its end of its target in
    /// the world, as `FROM_CENTER_3D`, and at each strafe's tick, that one too, strafes at its
    /// target plus `length × (start − d) ÷ (start − end)` along its heading, `d` its distance in
    /// the world, as `DeliverPayloadAIUpdate::update` walks its strafe point as the dive goes on.
    pub(crate) fn step(&mut self, now: Tick, at: Vec3, way: [Num; 2]) -> DiveStep {
        let DivePlan { start, end, strafe } = self.plan;
        match self.phase {
            DivePhase::Before => {
                let target = self.target.ground();
                if at.ground().distance_order(target, start) == Ordering::Greater {
                    return DiveStep::HOLDS;
                }
                self.phase = DivePhase::Diving {
                    next: now.after(Ticks::ONE),
                };
                DiveStep {
                    turn: Some(DiveTurn::Starts),
                    strafe: None,
                }
            }
            DivePhase::Diving { next } => {
                let strafe = strafe.filter(|_| next <= now).map(|strafe| {
                    self.phase = DivePhase::Diving {
                        next: now.after(strafe.every),
                    };
                    let done = start - at.distance(self.target);
                    let along = strafe
                        .length
                        .checked_mul_div(done, start - end, Rounding::NearestEven)
                        .expect("a strafe's walk within the world's bound fits a `Num`");
                    Vec3::new(
                        self.target.x + way[0] * along,
                        self.target.y,
                        self.target.z + way[1] * along,
                    )
                });
                let ends = at.distance_order(self.target, end) != Ordering::Greater;
                if ends {
                    self.phase = DivePhase::After;
                }
                DiveStep {
                    turn: ends.then_some(DiveTurn::Ends),
                    strafe,
                }
            }
            DivePhase::After => DiveStep::HOLDS,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dive_starts_within_its_start_strafes_along_its_heading_and_ends_within_its_end() {
        // A dive at a target 2 m up from 100 m to 50, strafing every 2 ticks up to 60 m along its
        // heading, toward −x, each strafe at the target's height.
        let strafe = RunStrafe {
            action: ActionId::new(0),
            rank: Rank::FIRST,
            every: Ticks::new(2),
            length: Num::int(60),
        };
        let plan = DivePlan {
            start: Num::int(100),
            end: Num::int(50),
            strafe: Some(strafe),
        };
        let target = Vec3::new(Num::ZERO, Num::int(2), Num::ZERO);
        let mut dive = RunDive::new(plan, target);
        let way = [-Num::ONE, Num::ZERO];
        let at = |x: i64, up: i64| Vec3::new(Num::int(x), Num::int(up + 2), Num::ZERO);
        let strafes = |turn, x: i64| DiveStep {
            turn,
            strafe: Some(Vec3::new(Num::int(x), Num::int(2), Num::ZERO)),
        };
        let starts = DiveStep {
            turn: Some(DiveTurn::Starts),
            strafe: None,
        };
        // 101 m off on the ground plane is past its start; 100, 60 up, is within, though 116 off
        // in the world: it starts, its first strafe due the next tick.
        assert_eq!(dive.step(Tick::new(0), at(101, 0), way), DiveStep::HOLDS);
        assert_eq!(dive.step(Tick::new(1), at(100, 60), way), starts);
        assert_eq!(dive.phase, DivePhase::Diving { next: Tick::new(2) });
        // At 80 along and 60 up, 100 off in the world: 60 × (100 − 100) ÷ (100 − 50) = 0 along.
        assert_eq!(dive.step(Tick::new(2), at(80, 60), way), strafes(None, 0));
        // At 64 and 48, 80 off: no strafe due till tick 4, and not within 50.
        assert_eq!(dive.step(Tick::new(3), at(64, 48), way), DiveStep::HOLDS);
        // At 48 and 36, 60 off: 60 × 40 ÷ 50 = 48 along its heading.
        assert_eq!(dive.step(Tick::new(4), at(48, 36), way), strafes(None, -48));
        // At 24 and 32, 40 off, within 50: it ends, strafing once more, 60 × 60 ÷ 50 = 72 along.
        let ends = strafes(Some(DiveTurn::Ends), -72);
        assert_eq!(dive.step(Tick::new(6), at(24, 32), way), ends);
        assert_eq!(dive.phase, DivePhase::After);
        assert_eq!(dive.step(Tick::new(8), at(0, 0), way), DiveStep::HOLDS);
        // Of no strafe, it starts and ends alike, strafing nothing, exactly 50 off within its end.
        let plain = DivePlan {
            strafe: None,
            ..plan
        };
        let mut plain = RunDive::new(plain, target);
        assert_eq!(plain.step(Tick::new(0), at(100, 80), way), starts);
        assert_eq!(plain.step(Tick::new(1), at(40, 40), way), DiveStep::HOLDS);
        let ends = DiveStep {
            turn: Some(DiveTurn::Ends),
            strafe: None,
        };
        assert_eq!(plain.step(Tick::new(2), at(30, 40), way), ends);
    }
}
