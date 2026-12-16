use bevy_ecs::resource::Resource;
use campfire_common::Tick;
use campfire_declarations::{Report, Role};
use campfire_sim::StableId;

/// The units production made in the tick `tick`, in the order it made them: each a train's unit
/// as it leaves and each building as its site completes, which a mode's tallies count
/// (04-capabilities/games.md, Made at production's end). Not state: the first unit made in a tick empties
/// what an earlier tick made, and the Mode stage of the same tick reads it.
#[derive(Resource, Debug, Default)]
pub struct MadeUnits {
    tick: Tick,
    units: Vec<StableId>,
}

impl MadeUnits {
    /// Records `unit`, made in the tick `now`.
    pub(crate) fn push(&mut self, now: Tick, unit: StableId) {
        if self.tick != now {
            self.units.clear();
            self.tick = now;
        }
        self.units.push(unit);
    }

    /// The units made in the tick `now`, in the order they were made; none when the record
    /// holds another tick's.
    pub fn of(&self, now: Tick) -> &[StableId] {
        if self.tick == now { &self.units } else { &[] }
    }
}

/// A match that computes the whole state alone holds it, as a client's makes no unit.
impl Report for MadeUnits {
    fn installed(role: &Role) -> Option<Self> {
        role.computes_state().then(Self::default)
    }
}

#[cfg(test)]
mod tests {
    use std::array;

    use campfire_common::Tick;
    use campfire_sim::IdAllocator;

    use crate::made_units::MadeUnits;

    #[test]
    fn a_tick_s_first_unit_empties_an_earlier_tick_s() {
        let mut ids = IdAllocator::default();
        let [a, b, c] = array::from_fn(|_| ids.allocate());
        let mut made = MadeUnits::default();
        assert_eq!(made.of(Tick::ZERO), &[]);
        made.push(Tick::new(4), a);
        made.push(Tick::new(4), b);
        // Tick 4 holds a and b in their order; tick 5 none yet, nor tick 3.
        assert_eq!(made.of(Tick::new(4)), &[a, b]);
        assert_eq!(made.of(Tick::new(5)), &[]);
        assert_eq!(made.of(Tick::new(3)), &[]);
        made.push(Tick::new(5), c);
        assert_eq!(made.of(Tick::new(5)), &[c]);
        assert_eq!(made.of(Tick::new(4)), &[]);
    }
}
