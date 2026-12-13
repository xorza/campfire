use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_math::{Distance, Num, SinCos, Vec3};
use campfire_units::Life;
use campfire_values::{Share, TimeTooLarge, UnitType};

use crate::error::ProductionDataError;
use crate::follow_data::{FollowData, FollowGuardData, FollowReachData};
use crate::repair_data::RepairData;

/// A unit type's `follow` as a match reads it, package data and not state
/// (04-capabilities/production.md, A tied unit may follow its maker): its period in whole ticks, at
/// least one, its guard, its reaches toward its maker's target and goal, and the share of its
/// maker's most life below which it mends its maker first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowSpec {
    pub period: Ticks,
    pub guard: FollowGuardData,
    pub attack: Option<FollowReachData>,
    pub scout: Option<FollowReachData>,
    pub mend: Option<Share>,
}

/// A follower as its period comes: where it stands and whether it stands idle, and where its
/// maker stands, what it attacks, where it walks, its life and the follower's guard offset from
/// it, none until its first guard move draws one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FollowAt {
    pub(crate) follower: Vec3,
    pub(crate) idle: bool,
    pub(crate) maker: Vec3,
    pub(crate) victim: Option<Vec3>,
    pub(crate) goal: Option<Vec3>,
    pub(crate) life: Option<Life>,
    pub(crate) offset: Option<Vec3>,
}

/// What a follower does as its period comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FollowStep {
    /// It repairs its maker.
    Mend,
    /// It walks to the point, over its maker's target or toward its maker's goal.
    Go(Vec3),
    /// It walks to its maker's place moved by its new guard offset.
    Guard(Vec3),
    /// It goes on as it does.
    Stay,
}

impl PerId<UnitType> for FollowSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl FollowSpec {
    /// The `follow` of each unit type that stands; an error for a period too long to count in
    /// ticks, or a mend of a type that does not repair.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(&data) = unit.data.section::<FollowData>() else {
                continue;
            };
            let at = || BookPlace::UnitType(unit.place());
            let period = cx.rate().ticks(u64::from(data.period_ms));
            let period = period.ok_or_else(|| BookError::rule(unit.package, at(), TimeTooLarge))?;
            if data.mend.is_some() && unit.data.section::<RepairData>().is_none() {
                let problem = ProductionDataError::MendUnrepaired;
                return Err(BookError::rule(unit.package, at(), problem));
            }
            let spec = Self {
                // A look each tick at the least, as a period of none would look again within its
                // tick.
                period: period.max(Ticks::new(1)),
                guard: data.guard,
                attack: data.attack,
                scout: data.scout,
                mend: data.mend.map(|mend| mend.below),
            };
            book.set(unit.unit_type, spec);
        }
        Ok(book.build())
    }

    /// What a follower `at` does, the first that holds of: mend its maker below its mend's
    /// share; go over its maker's victim, to it within its attack's range of the follower, else
    /// to the point that range from its maker toward it; go toward its maker's goal while the
    /// goal lies past half its guard's range from its maker, to it within its scout's range of
    /// the follower, else to the point that range from its maker toward it; mend its maker hurt;
    /// and guard: while it stands idle past its settle from its maker's place moved by its
    /// offset, or lies past twice its guard's range from its maker whatever it does, go to its
    /// maker's place moved by a new offset of its guard's range. Each point of the attack and the
    /// scout moves by their wander, its direction `turn` draws as a share of a whole turn, as is
    /// a new offset's. The ranges to a victim and a goal are measured on the ground between
    /// centres, and the guard's in space, as `SlavedUpdate` measures them; every point stands at
    /// its maker's height (04-capabilities/production.md, A tied unit may follow its maker;
    /// 04-capabilities/production.md, A follower mends its maker).
    pub(crate) fn step(&self, at: &FollowAt, mut turn: impl FnMut() -> Num) -> FollowStep {
        let below = |share: Share| {
            at.life
                .is_some_and(|life| share.exceeds(life.current(), life.max()))
        };
        if self.mend.is_some_and(below) {
            return FollowStep::Mend;
        }
        let mut toward = |reach: FollowReachData, place: Vec3| {
            let to = if at.follower.within_ground(place, reach.range.get()) {
                place.ground()
            } else {
                at.maker
                    .ground()
                    .step_toward(place.ground(), reach.range.get())
            };
            let to = to + offset(reach.wander, turn());
            FollowStep::Go(Vec3::new(to.x, at.maker.y, to.z))
        };
        if let (Some(attack), Some(victim)) = (self.attack, at.victim) {
            return toward(attack, victim);
        }
        let half_guard = self.guard.range.get() / Num::int(2);
        let scouted = at
            .goal
            .filter(|&goal| !at.maker.within_ground(goal, half_guard));
        if let (Some(scout), Some(goal)) = (self.scout, scouted) {
            return toward(scout, goal);
        }
        if self.mend.is_some() && below(Share::ALL) {
            return FollowStep::Mend;
        }
        let pinned = at.maker + at.offset.unwrap_or(Vec3::ZERO);
        let range = self.guard.range.get();
        let far = at.idle && !at.follower.within(pinned, self.guard.settle.get());
        let strays = !at.follower.within(at.maker, range * Num::int(2));
        if far || strays {
            return FollowStep::Guard(offset(self.guard.range, turn()));
        }
        FollowStep::Stay
    }
}

/// The offset of `length` on the ground in the direction `share` of a whole turn about the up
/// axis from the x axis, counter-clockwise seen from above.
fn offset(length: Distance, share: Num) -> Vec3 {
    let turn = SinCos::of_degrees(share * Num::int(360));
    Vec3::new(length.get(), Num::ZERO, Num::ZERO).rotated_y(turn)
}

#[cfg(test)]
mod tests;
