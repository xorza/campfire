use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_sim::SimResource;
use campfire_values::UnitType;
use serde::{Deserialize, Serialize};

use crate::priority_set_id::PrioritySetId;

/// The sets of target priorities the mode's scripts make, by their ids, each a set a unit may rank
/// its targets by (04-capabilities/control.md, A unit may rank its targets by a set of priorities):
/// state, as a script changes a set as the match runs and each unit of the set ranks by it as it
/// stands, as each unit of Zero Hour points at its set (`AIUpdateInterface::getAttackInfo`).
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PrioritySets(Vec<PrioritySet>);

/// A set of target priorities: the priority of each type it names, and its default for the rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrioritySet {
    default: i64,
    /// By type, each once, in the types' order.
    types: Vec<TypePriority>,
}

/// The priority of the units of a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct TypePriority {
    unit_type: UnitType,
    priority: i64,
}

impl PrioritySet {
    /// The set no script changed: each type's priority 1, as Zero Hour's `ATTACK_PRIORITY_DEFAULT`,
    /// which ranks targets by distance alone.
    pub const NONE: Self = Self {
        default: 1,
        types: Vec::new(),
    };

    /// The priority of the types it names none of.
    pub const fn default_priority(&self) -> i64 {
        self.default
    }

    /// The priority of the units of `unit_type`.
    pub fn of(&self, unit_type: UnitType) -> i64 {
        self.at(unit_type)
            .map_or(self.default, |at| self.types[at].priority)
    }

    fn at(&self, unit_type: UnitType) -> Result<usize, usize> {
        self.types
            .binary_search_by_key(&unit_type, |held| held.unit_type)
    }
}

impl PrioritySets {
    /// The set `id`; one no script changed is `PrioritySet::NONE`.
    pub fn get(&self, id: PrioritySetId) -> &PrioritySet {
        static NONE: PrioritySet = PrioritySet::NONE;
        self.0.get(id.index()).unwrap_or(&NONE)
    }

    /// Sets the priority of `unit_type` in the set `id` to `priority`.
    pub(crate) fn set_type(&mut self, id: PrioritySetId, unit_type: UnitType, priority: i64) {
        let set = self.set_mut(id);
        match set.at(unit_type) {
            Ok(at) => set.types[at].priority = priority,
            Err(at) => set.types.insert(
                at,
                TypePriority {
                    unit_type,
                    priority,
                },
            ),
        }
    }

    /// Sets the priority of the types the set `id` names none of to `priority`.
    pub(crate) fn set_default(&mut self, id: PrioritySetId, priority: i64) {
        self.set_mut(id).default = priority;
    }

    fn set_mut(&mut self, id: PrioritySetId) -> &mut PrioritySet {
        if self.0.len() <= id.index() {
            self.0.resize(id.index() + 1, PrioritySet::NONE);
        }
        &mut self.0[id.index()]
    }
}

impl SimResource for PrioritySets {
    const NAME: &'static str = "orders.priority_sets";

    // At most a set of each id, each of its types once, in their order.
    fn check(&self, _: &World) -> bool {
        let ordered = |set: &PrioritySet| {
            (set.types.windows(2)).all(|pair| pair[0].unit_type < pair[1].unit_type)
        };
        self.0.len() <= PrioritySetId::COUNT && self.0.iter().all(ordered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_gives_its_types_their_priorities_and_the_rest_its_default() {
        let [first, second, third] = [0, 1, 2].map(UnitType::new);
        let mut sets = PrioritySets::default();
        let id = PrioritySetId::from_int(3).unwrap();
        // A set no script changed gives each type 1, as do the sets of the ids below one changed.
        assert_eq!(sets.get(id).of(first), 1);
        sets.set_type(id, third, 50);
        sets.set_type(id, first, 0);
        sets.set_default(id, -2);
        sets.set_type(id, third, 70);
        assert_eq!(
            [first, second, third].map(|of| sets.get(id).of(of)),
            [0, -2, 70]
        );
        let below = PrioritySetId::from_int(2).unwrap();
        assert_eq!(sets.get(below), &PrioritySet::NONE);
        assert_eq!(sets.0.len(), 4);
        assert!(sets.check(&World::new()));
        // Each type once, in order: a restore of two types out of order is refused.
        sets.0[3].types.swap(0, 1);
        assert!(!sets.check(&World::new()));
        // 256 ids, from 0 to 255.
        assert_eq!(
            PrioritySetId::from_int(255).map(PrioritySetId::index),
            Some(255)
        );
        assert_eq!([256, -1].map(PrioritySetId::from_int), [None, None]);
    }
}
