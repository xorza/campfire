use campfire_geometry::{Placed, Shape};
use campfire_math::{Num, Vec3};
use campfire_units::{Body, UnitSight, WalkGoal};
use campfire_values::{ActionId, Rank};

use crate::action::{Action, Aim};
use crate::action_call::{ActionCall, ResolvedCast};
use crate::action_range::ActionRange;
use crate::action_target::ActionTarget;
use crate::range_fit::RangeFit;
use crate::rank_values::RankValues;
use crate::slot_aim::SlotAim;
use crate::targets::Targets;

/// An action that passes its checks: its id, the target it keeps, none for an action that takes
/// none whatever its order named, and the action and its values at the slot's rank.
#[derive(Debug)]
pub struct CheckedAction<'a> {
    pub id: ActionId,
    pub target: ActionTarget,
    pub action: &'a Action,
    pub rank: Rank,
    pub values: RankValues,
}

impl CheckedAction<'_> {
    /// How the cast `call` it checked resolves: at the target it keeps.
    pub const fn resolved(&self, call: ActionCall) -> ResolvedCast {
        let aim = SlotAim {
            slot: call.aim.slot,
            target: self.target,
        };
        ResolvedCast {
            action: self.id,
            kept: self.action.cooldown.kept(),
            call: ActionCall {
                aim,
                start: call.start,
            },
            rank: self.rank,
            values: self.values,
        }
    }

    /// Moves a point it aims at beyond its range in to the range, along the line from the unit
    /// at `from` with a body of `shape`, when its aim clamps, as `targets` measure reach: the
    /// farthest point along the line that it reaches.
    pub fn clamp<S: UnitSight>(&mut self, from: Vec3, shape: Shape, targets: &Targets<'_, '_, S>) {
        let (Aim::Point { clamp: true }, ActionRange::Meters(range), ActionTarget::Point(at)) =
            (&self.action.aim, self.values.range, self.target)
        else {
            return;
        };
        if targets.reaches_point(Placed::new(from, shape), range, at) {
            return;
        }
        let reaches = |step: Num| {
            targets.reaches_point(
                Placed::new(from, shape),
                range,
                targets.toward(from, at, step),
            )
        };
        let most = (range.get())
            .checked_add(shape.bound())
            .expect("a reach past every number reaches every point");
        // The body's edge lies anywhere within its bound along the line, and a step rounds once in
        // each coordinate, so the farthest step that reaches is searched for, in at most a turn
        // for each bit of a number: the position reaches, as it lies inside the body, and a step
        // past the bound and the range does not.
        let (mut reaching, mut past) = (Num::ZERO, most + Num::from_bits(1));
        while past - reaching > Num::from_bits(1) {
            let middle = Num::from_bits(i64::midpoint(reaching.to_bits(), past.to_bits()));
            if reaches(middle) {
                reaching = middle;
            } else {
                past = middle;
            }
        }
        self.target = ActionTarget::Point(targets.toward(from, at, reaching));
    }

    /// How its target lies from a unit at `from` with `body`, as `targets` measure reach: against
    /// its range and its minimum range from a unit's body, or of a point it aims at; within reach
    /// for an action of global reach and no minimum, one that aims at a direction, or one with no
    /// target; beyond it for a unit that lives no more. A kind tests its own bounds of reach past
    /// it, as a weapon its pitch. The reach counts only when an action starts.
    pub fn reach<S: UnitSight>(
        &self,
        from: Vec3,
        body: Option<&Body>,
        targets: &Targets<'_, '_, S>,
    ) -> RangeFit {
        let ground = targets.ground();
        let from = Body::volume(body, from, ground);
        let to = match (&self.action.aim, self.target) {
            (Aim::Unit { .. }, ActionTarget::Unit(target)) => targets.volume_of(target),
            (Aim::Point { .. }, ActionTarget::Point(at)) => Some(Body::volume(None, at, ground)),
            _ => return RangeFit::Within,
        };
        to.map_or(RangeFit::Far, |to| targets.reach(from, &self.values, to))
    }

    /// Where a unit at `from` with `body` walks on into its target unit, a container it enters:
    /// the place its body touches the living unit's, along the line between them, as Zero Hour's
    /// rider moves until its collision with the container puts it inside; none for a target that
    /// is no living unit.
    pub fn walk_in<S: UnitSight>(
        &self,
        from: Vec3,
        body: Option<&Body>,
        targets: &Targets<'_, '_, S>,
    ) -> Option<WalkGoal> {
        let ActionTarget::Unit(target) = self.target else {
            return None;
        };
        let unit = targets.target(target)?;
        let from = Placed::new(from, Body::shape_of(body));
        let at = targets.touching(from, Placed::new(unit.position, unit.shape));
        Some(WalkGoal::Into { unit: target, at })
    }

    /// Where a unit at `from` with `body` walks to bring its target, which lies `reach` from it,
    /// within its reach: to the living unit's place or the point beyond its range, and straight
    /// away from it to halfway between its minimum and its range nearer than its minimum; none
    /// within reach, or for an action that aims at nothing or along a direction.
    pub fn walk_to<S: UnitSight>(
        &self,
        from: Vec3,
        body: Option<&Body>,
        reach: RangeFit,
        targets: &Targets<'_, '_, S>,
    ) -> Option<Vec3> {
        let to = match (&self.action.aim, self.target) {
            (Aim::Unit { .. }, ActionTarget::Unit(target)) => {
                let unit = targets.target(target)?;
                Placed::new(unit.position, unit.shape)
            }
            (Aim::Point { .. }, ActionTarget::Point(at)) => Placed::point(at),
            _ => return None,
        };
        let from = Placed::new(from, Body::shape_of(body));
        targets.walk_to(from, to, &self.values, reach)
    }
}
