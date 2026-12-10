use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Changed, Has};
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{ParamSet, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionSlots, Caster, RankToggle, SlotTimes, UseGroup};
use campfire_declarations::Cache;
use campfire_sim::TickClock;
use campfire_stats::{PoolBook, UnitPools};
use campfire_units::Dead;
use campfire_values::{Motion, UnitTags};

/// The toggles that are on, which drain their pools or turn off as each tick starts.
#[derive(Debug)]
pub struct Toggles;

/// The units that held a toggle on as the last run of the toggles ended. Derived, never state:
/// a toggle turns on only as its unit's times change, which a restore marks of every unit, so a
/// load in place clears it and the next run finds them again.
#[derive(Resource, Debug, Default)]
pub(crate) struct ToggledOn {
    units: Vec<Entity>,
}

impl Cache for ToggledOn {
    fn installed(_: &World) -> Option<Self> {
        Some(Self::default())
    }

    fn clear(&mut self) {
        self.units.clear();
    }
}

/// The units whose toggles a run keeps.
type ToggleUnits<'w, 's> = Query<
    'w,
    's,
    (
        &'static ActionSlots,
        &'static mut SlotTimes,
        UnitPools,
        Option<&'static UnitTags>,
        Option<&'static UseGroup>,
        Has<Dead>,
    ),
>;

impl Toggles {
    /// Keeps each toggle that is on, as each tick starts, before the holds follow: death or a tag
    /// that blocks casting turns it off; one that drains takes a tick's share of each second's
    /// cost from each pool it names, down to 0, and a pool it empties, that the unit lacks, or
    /// that falls below its share `off_below` of its maximum turns it off (04-capabilities/
    /// actions.md, A toggle drains each tick). The server alone runs it, as a client's pools come
    /// from the server. Only a unit with a toggle on has one to keep, and a toggle turns on only
    /// as its unit's times change: so a run visits the units of `on`, which held a toggle on as
    /// the last run ended, and those whose times changed since.
    pub(super) fn run_toggles(
        (clock, book, life): (TickClock<'_>, Res<'_, ActionBook>, Res<'_, PoolBook>),
        mut units: ParamSet<
            '_,
            '_,
            (
                Query<'_, '_, Entity, Changed<SlotTimes>>,
                ToggleUnits<'_, '_>,
            ),
        >,
        mut on: ResMut<'_, ToggledOn>,
    ) {
        let on = &mut on.units;
        on.extend(&units.p0());
        on.sort_unstable();
        on.dedup();
        let hz = clock.rate().hz().get();
        let life = life.life();
        let mut units = units.p1();
        on.retain(|&entity| {
            let Ok((slots, mut times, pools, tags, used, dead)) = units.get_mut(entity) else {
                return false;
            };
            let mut pools = pools.of(life);
            for (at, slot) in slots.indexed() {
                if !times.slot(at).is_some_and(|time| time.toggle) {
                    continue;
                }
                // A tag that blocks casting turns a toggle off; a forced move does not.
                let caster = Caster::of(tags, Motion::Own, used);
                if dead || caster.blocked(Some(slot), &book) {
                    times.toggle_off(at);
                    continue;
                }
                let toggle = slot
                    .values_in(&book)
                    .and_then(|values| values.toggle.as_ref())
                    .expect("a toggle that is on has its rule");
                let RankToggle::Second(drain) = toggle else {
                    continue;
                };
                let mut off = false;
                for (pool, pool_drain) in drain.iter() {
                    let Some(max) = pools.read().max(pool) else {
                        off = true;
                        continue;
                    };
                    pools.drain(pool, pool_drain.per_second(max), hz);
                    let current = pools.read().current(pool).expect("a pool the unit has");
                    off |= pool_drain.turns_off(current, max);
                }
                if off {
                    times.toggle_off(at);
                }
            }
            times.iter().any(|time| time.toggle)
        });
    }
}
