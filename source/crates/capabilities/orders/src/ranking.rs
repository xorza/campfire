use core::cmp::Reverse;

use bevy_ecs::entity::Entity;
use bevy_ecs::system::Query;
use campfire_math::Num;
use campfire_sim::StableId;
use campfire_units::RiderTypes;
use campfire_values::UnitType;

use crate::priority_book::PriorityBook;
use crate::priority_sets::{PrioritySet, PrioritySets};
use crate::target_priorities::TargetPriorities;

/// How a scan of a unit ranks the units it may take (04-capabilities/control.md, A unit may rank
/// its targets by a set of priorities): by the set of priorities the unit holds, none for a unit of
/// none, which ranks them by distance alone, as each priority of no set is the same; and the
/// distance that takes a point off a priority, none for priorities that stand at every distance.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ranking<'a> {
    set: Option<&'a PrioritySet>,
    step: Option<Num>,
}

/// A unit a scan may take, by its rank, the least the best: the greatest of its priority less a
/// point a step of its distance, but at least 1, then the greatest priority, then the nearest,
/// then the lower stable id, as `AI::findClosestEnemy` keeps the first nearest of the greatest
/// priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TargetRank {
    standing: Reverse<i64>,
    priority: Reverse<i64>,
    /// How far it lies, squared, in raw units, as `Vec3::length_squared_bits` gives it.
    distance: u128,
    pub(crate) id: StableId,
}

/// A unit a scan may take: its stable id, its entity, and how far it lies, squared, in raw units,
/// as `Vec3::length_squared_bits` gives it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RankedUnit {
    pub(crate) id: StableId,
    pub(crate) entity: Entity,
    pub(crate) distance: u128,
}

/// The type of each unit and the types of a container's riders, which a ranking of a set reads.
pub(crate) type RankedTypes<'w, 's> =
    Query<'w, 's, (Option<&'static UnitType>, Option<&'static RiderTypes>)>;

impl<'a> Ranking<'a> {
    /// The ranking of a unit that holds `held`, of `sets`, by the step of `book`.
    pub(crate) fn of(
        held: Option<&TargetPriorities>,
        sets: &'a PrioritySets,
        book: &PriorityBook,
    ) -> Self {
        Self {
            set: held.map(|held| sets.get(held.0)),
            step: book.0,
        }
    }

    /// The rank of `unit`, whose types `types` holds; none for one of priority 0, which the scan
    /// never takes. A container takes the greatest priority of its own and its riders', once its
    /// own is not 0.
    pub(crate) fn rank(self, unit: RankedUnit, types: &RankedTypes<'_, '_>) -> Option<TargetRank> {
        let RankedUnit {
            id,
            entity,
            distance,
        } = unit;
        let Some(set) = self.set else {
            let priority = PrioritySet::NONE.default_priority();
            return Some(TargetRank {
                standing: Reverse(priority),
                priority: Reverse(priority),
                distance,
                id,
            });
        };
        let (unit_type, riders) = types.get(entity).unwrap_or((None, None));
        let own = unit_type.map_or_else(|| set.default_priority(), |&unit_type| set.of(unit_type));
        if own == 0 {
            return None;
        }
        let riders = riders.into_iter().flat_map(RiderTypes::iter);
        let priority = riders.map(|rider| set.of(rider)).fold(own, i64::max);
        let steps = self.step.map_or(0, |step| Self::steps(distance, step));
        Some(TargetRank {
            standing: Reverse(priority.saturating_sub(steps).max(1)),
            priority: Reverse(priority),
            distance,
            id,
        })
    }

    /// How many whole `step`s, above 0, the distance of the squared raw units `distance` holds:
    /// ⌊√d / s⌋ = ⌊√⌊d / s²⌋⌋, exact.
    fn steps(distance: u128, step: Num) -> i64 {
        let step = u128::from(step.to_bits().unsigned_abs());
        debug_assert!(step > 0, "a priority's step is above 0");
        let steps = (distance / (step * step)).isqrt();
        i64::try_from(steps).unwrap_or(i64::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_takes_a_point_off_for_each_whole_step_of_a_distance() {
        // A step of 2 m: ⌊d / 2⌋ points for d = 0, 1.99, 2, 3, 7.5 and 8 m, each distance squared
        // in raw units, as a scan measures it.
        let squared = |meters: Num| {
            let raw = u128::from(meters.to_bits().unsigned_abs());
            raw * raw
        };
        let two = Num::int(2);
        let distances = [
            Num::ZERO,
            Num::int(2) - Num::from_bits(1),
            two,
            Num::int(3),
            Num::int(15) / two,
            Num::int(8),
        ];
        assert_eq!(
            distances.map(|meters| Ranking::steps(squared(meters), two)),
            [0, 0, 1, 1, 3, 4]
        );
        // A step of 0.5 m: 3 m is 6 of them.
        assert_eq!(Ranking::steps(squared(Num::int(3)), Num::ONE / two), 6);
    }
}
