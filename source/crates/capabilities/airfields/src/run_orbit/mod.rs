use std::cmp::Ordering;

use campfire_common::{Tick, Ticks};
use campfire_math::{Num, Vec3};
use campfire_values::{ActionId, Rank};
use serde::{Deserialize, Serialize};

/// An aircraft's orbit: its plan, the `target` it circles, its `mark`, where its player last aimed
/// it, and how it stands, as Zero Hour's `SpectreGunshipUpdate` keeps its initial target, its
/// override destination and its status (04-capabilities/airfields.md, A run may orbit;
/// 04-capabilities/airfields.md, An orbit fires at its mark).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RunOrbit {
    pub(crate) plan: OrbitPlan,
    pub(crate) target: Vec3,
    pub(crate) mark: Vec3,
    pub(crate) phase: OrbitPhase,
}

/// A run's orbit as its call fixed it: its circle's `radius` and its `lead`, from 0 to 1, how
/// long it circles, and its fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OrbitPlan {
    pub(crate) radius: Num,
    pub(crate) lead: Num,
    pub(crate) time: Ticks,
    pub(crate) fire: FirePlan,
}

/// An orbit's fire as its call fixed it: how far its mark goes from its target, how far about the
/// mark it looks, how near the aircraft it passes a unit over, the ticks between two looks, the
/// meters its shot walks a tick, the ticks its shot stands at the mark before its second fires,
/// and its second, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FirePlan {
    pub(crate) reach: Num,
    pub(crate) sight: Num,
    pub(crate) clear: Num,
    pub(crate) every: Ticks,
    pub(crate) step: Num,
    pub(crate) lag: Ticks,
    pub(crate) second: Option<SecondPlan>,
}

/// An orbit's second weapon as its call fixed it: `action` cast at `rank`, up to `spread` whole
/// meters off its shot's point on each axis of the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SecondPlan {
    pub(crate) action: ActionId,
    pub(crate) rank: Rank,
    pub(crate) spread: Num,
}

/// Where an aircraft stands in its orbit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum OrbitPhase {
    /// It flies in toward its circle, holding its fire.
    Inserting,
    /// It circles and fires, until `until`.
    Orbiting(OrbitFiring),
}

/// An orbiting aircraft's fire: the tick it circles until, the tick of its next look, the point
/// its shot walks toward, the mark as its last look found it, its shot's point, and the ticks that
/// point has stood there, as `SpectreGunshipUpdate` keeps its escape frame, its position to shoot
/// at, its gattling's target position and its howitzer's counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct OrbitFiring {
    pub(crate) until: Tick,
    pub(crate) next: Tick,
    pub(crate) toward: Vec3,
    pub(crate) shot: Vec3,
    pub(crate) stood: u64,
}

/// What an orbit does in a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OrbitStep {
    /// Its aircraft flies toward `to`, and looks as `fire` says, if it looks.
    Flies { to: Vec3, fire: Option<OrbitFire> },
    /// Its time is up: its aircraft ceases fire and flies off.
    Departs,
}

/// An orbit's look: about `look`, its mark, for a unit to attack, else at `shot`, its shot's
/// point, and whether its second fires there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OrbitFire {
    pub(crate) look: Vec3,
    pub(crate) shot: Vec3,
    pub(crate) second: bool,
}

impl RunOrbit {
    /// The orbit of `plan` about `target`, flying in, its mark at its target.
    pub(crate) const fn new(plan: OrbitPlan, target: Vec3) -> Self {
        Self {
            plan,
            target,
            mark: target,
            phase: OrbitPhase::Inserting,
        }
    }

    /// Aims its mark at `[x, z]` on the ground, at its target's height, held within its reach of
    /// its target, as `SpectreGunshipUpdate` holds its override destination within its attack
    /// area less its reticle.
    pub(crate) fn aim(&mut self, [x, z]: [Num; 2]) {
        let at = Vec3::new(x, self.target.y, z);
        self.mark = self.target.step_toward(at, self.plan.fire.reach);
    }

    /// Steps the orbit in tick `now` for its aircraft at `at`. Once its time is up it departs.
    /// Else it flies toward its target plus `radius × (lead · p + (1 − lead) · q)`, `p` the unit
    /// vector from its target to it on the ground plane, none when it stands over it, and `q` that
    /// turned a quarter anticlockwise seen from above, at its own height, as
    /// `SpectreGunshipUpdate` moves to its satellite position each frame. Flying in, it starts to
    /// circle once strictly within its radius of its target on the ground plane, its time from
    /// then, its first look at the first tick from then of a count its looks' interval divides,
    /// its shot at its target. Circling, at each look's tick it looks
    /// about its mark, its shot walking toward the mark from then on, and its second fires once
    /// its shot has stood past its lag; then its shot walks its step toward that point, standing
    /// there once strictly within the step, as `SpectreGunshipUpdate` winds its gattling.
    pub(crate) fn step(&mut self, now: Tick, at: Vec3) -> OrbitStep {
        let OrbitPlan {
            radius,
            lead,
            time,
            fire,
        } = self.plan;
        if let OrbitPhase::Orbiting(firing) = self.phase
            && firing.until <= now
        {
            return OrbitStep::Departs;
        }
        let out = self
            .target
            .ground_offset(at)
            .normalized()
            .unwrap_or(Vec3::ZERO);
        let ahead = Vec3::new(out.z, Num::ZERO, -out.x);
        let led = Num::ONE - lead;
        let to = Vec3::new(
            self.target.x + (out.x * lead + ahead.x * led) * radius,
            at.y,
            self.target.z + (out.z * lead + ahead.z * led) * radius,
        );
        if self.phase == OrbitPhase::Inserting
            && at.ground().distance_order(self.target.ground(), radius) == Ordering::Less
        {
            // Its first look falls on the first tick, from then on, of a count of ticks since the
            // match's start that its looks' interval divides, as `SpectreGunshipUpdate` looks at
            // each frame whose count its firing rate divides; at each tick, of no interval.
            let next = now.get().checked_next_multiple_of(fire.every.get());
            self.phase = OrbitPhase::Orbiting(OrbitFiring {
                until: now.after(time),
                next: next.map_or(now, Tick::new),
                toward: self.target,
                shot: self.target,
                stood: 0,
            });
        }
        let OrbitPhase::Orbiting(firing) = &mut self.phase else {
            return OrbitStep::Flies { to, fire: None };
        };
        let look = (firing.next <= now).then(|| {
            firing.next = now.after(fire.every);
            firing.toward = self.mark;
            OrbitFire {
                look: self.mark,
                shot: firing.shot,
                second: fire.second.is_some() && firing.stood > fire.lag.get(),
            }
        });
        if firing.shot.distance_order(firing.toward, fire.step) == Ordering::Less {
            firing.shot = firing.toward;
            firing.stood = firing.stood.saturating_add(1);
        } else {
            firing.shot = firing.shot.step_toward(firing.toward, fire.step);
            firing.stood = 0;
        }
        OrbitStep::Flies { to, fire: look }
    }

    /// Whether its places lie within the world's bound, its mark within its reach of its target,
    /// and its lead from 0 to 1.
    pub(crate) fn holds(&self) -> bool {
        let places = match self.phase {
            OrbitPhase::Inserting => [self.target, self.mark, self.target, self.target],
            OrbitPhase::Orbiting(firing) => [self.target, self.mark, firing.toward, firing.shot],
        };
        places.iter().all(|place| place.within_bound())
            && self.mark.within(self.target, self.plan.fire.reach)
            && (Num::ZERO..=Num::ONE).contains(&self.plan.lead)
    }
}

#[cfg(test)]
mod tests;
