// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]
#![expect(
    clippy::type_complexity,
    reason = "a Bevy query names its data and its filters in one type"
)]

use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use campfire_actions::{
    Action, ActionBook, ActionTarget, ActionsSystems, CastSpends, OnChannelTick, OnResolve,
};
use campfire_common::EnumAll;
use campfire_declarations::{
    ClientForm, Declarations, InstallCx, Module, ModuleSystems, ServerForm, SetPlace,
};
use campfire_deliveries::Deliverers;
use campfire_script::{ApiVersion, ScriptValue, Status, View};
use campfire_sim::Capability;
use campfire_units::Due;

use crate::casts::CastDue;
use crate::channels::{ChannelDue, OnInterrupt};
use crate::scripted_casts::ScriptedCasts;
use crate::toggles::ToggledOn;

mod abilities_api;
mod abilities_effect;
mod cast_data;
mod cast_reads;
mod casts;
mod channels;
mod error;
mod recharge_effect_data;
mod scripted_casts;
mod toggles;

pub use crate::abilities_api::AbilitiesApi;
pub use crate::cast_data::CastData;
pub use crate::casts::Casts;
pub use crate::channels::Channeling;
pub use crate::error::AbilitiesRefusal;
pub use crate::recharge_effect_data::RechargeEffectData;
pub use crate::toggles::Toggles;

/// The `abilities` capability: abilities in slots, cast through their checks, with the effect a
/// script describes.
#[derive(Debug)]
pub struct Abilities;

/// The steps of `abilities`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash, EnumAll)]
pub enum AbilitiesSystems {
    /// Before the holds follow: toggles pay their seconds or turn off.
    Toggles,
    /// The due casts start.
    StartCasts,
    /// After attacks strike and before the tick's projectiles launch: due casts resolve.
    Resolve,
}

impl ModuleSystems for AbilitiesSystems {
    const ALL: &'static [Self] = &Self::ALL;

    fn place(self) -> SetPlace {
        SetPlace::at(match self {
            Self::Toggles => ActionsSystems::Toggle,
            Self::StartCasts => ActionsSystems::Start,
            Self::Resolve => ActionsSystems::Cast,
        })
    }
}

impl Module for Abilities {
    const CAPABILITY: Option<Capability> = Some(Capability::Abilities);
    const NEEDS: &'static [Capability] = &[Capability::Stats];
    const USES: &'static [Capability] = &[];
    type Systems = AbilitiesSystems;

    fn declare<D: Declarations>(d: &mut D) {
        d.scratch::<Due<CastDue>>();
        d.scratch::<Due<ChannelDue>>();
        d.cache::<ToggledOn>();
        d.resource::<ScriptedCasts>();
        d.calls::<Deliverers>();
        d.calls::<CastSpends>();
        d.listed::<CastData>();
        d.listed::<RechargeEffectData>();
        d.api(AbilitiesApi::register);
        d.hook::<OnResolve>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnChannelTick>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnInterrupt>(Status::Runs(ApiVersion::FIRST));
    }

    /// Adds abilities to a match, on the core `Units` installs: in Hit, after attacks strike and
    /// before the tick's projectiles launch, due casts resolve: the delivery, the cost, the
    /// cooldown and the script's effects apply together, or none of them. A dash an instant cast
    /// starts is its delivery, whose end runs with the deliveries' hooks. The casts the mode's
    /// scripts gave run before them (04-capabilities/actions.md, A script may cast at once). A cast
    /// resolves in the
    /// script host; without the core's scripts, as on a client, a due cast of a unit it predicts
    /// only cools down, as the server's does. On the server, each toggle that is on pays its cost
    /// each second, as the toggle's cost is the server's. The channels and the toggles install
    /// only in a match whose actions have them (02-engine-core.md, Books before the install).
    fn install(cx: &mut InstallCx<'_, Self::Systems>) {
        let actions = cx.book::<ActionBook>();
        let channels = actions.is_some_and(|book| book.iter().any(Action::channels));
        let toggles = actions.is_some_and(|book| book.iter().any(Action::toggles));
        cx.by_role(
            AbilitiesSystems::StartCasts,
            Casts::start_casts::<ServerForm>,
            Casts::start_casts::<ClientForm>,
        );
        if channels {
            cx.unscripted_by_role(
                AbilitiesSystems::Resolve,
                (
                    Casts::predict_casts::<ServerForm>,
                    Channeling::predict_channels,
                )
                    .chain(),
                (
                    Casts::predict_casts::<ClientForm>,
                    Channeling::predict_channels,
                )
                    .chain(),
            );
            cx.scripted(
                AbilitiesSystems::Resolve,
                (
                    Casts::run_scripted,
                    Casts::collect_casts,
                    Casts::resolve_casts,
                    Channeling::collect_channels,
                    Channeling::run_channels,
                )
                    .chain(),
            );
        } else {
            cx.unscripted_by_role(
                AbilitiesSystems::Resolve,
                Casts::predict_casts::<ServerForm>,
                Casts::predict_casts::<ClientForm>,
            );
            cx.scripted(
                AbilitiesSystems::Resolve,
                (
                    Casts::run_scripted,
                    Casts::collect_casts,
                    Casts::resolve_casts,
                )
                    .chain(),
            );
        }
        cx.unscripted(AbilitiesSystems::Resolve, ScriptedCasts::clear);
        if toggles {
            cx.server(AbilitiesSystems::Toggles, Toggles::run_toggles);
        }
    }
}

impl Abilities {
    /// `target` as a script reads it: a living unit's handle, a point, or `()` for none or a
    /// unit no longer living.
    fn target(view: &View, target: ActionTarget) -> ScriptValue {
        match target {
            ActionTarget::None => ScriptValue::UNIT,
            ActionTarget::Unit(id) => view
                .living(id)
                .and_then(|_| view.unit(id))
                .map_or(ScriptValue::UNIT, ScriptValue::of),
            ActionTarget::Point(at) => ScriptValue::of(at),
        }
    }
}

#[cfg(feature = "internals")]
pub mod internals {
    use std::collections::BTreeMap;

    use bevy_ecs::world::World;
    use campfire_actions::{
        ActionProgress, ActionSlot, ActionSlots, ActionTarget, InProgress, ProgressDues, SlotTime,
        SlotTimes,
    };
    use campfire_math::Num;
    use campfire_script::internals::FailedCall;
    use campfire_script::{Hook, ScriptFailures};
    use campfire_sim::internals::SimWorldInternals;
    use campfire_sim::{SimWorld, StableId};
    use campfire_stats::{Applier, ModifierClocks, Modifiers, Pools, StatRule, Stats};
    use campfire_units::PoolId;
    use campfire_values::{PackageIndex, Stat};

    use crate::Abilities;

    /// Mana, the second of the match's pools, after the life pool.
    pub const MANA: PoolId = PoolId::new(1).unwrap();

    /// Rage, the third of the match's pools.
    pub const RAGE: PoolId = PoolId::new(2).unwrap();

    /// The stats of the scaling tests' mode, in its order: attack damage, an engine stat, first.
    pub fn scaling_stats() -> [Stat; 4] {
        let mut stats = ["attack_damage", "ability_power", "armor", "spell_vamp"]
            .map(|name| Stat::named(name).unwrap());
        stats.sort();
        stats
    }

    impl Abilities {
        /// Gives the match a stat book of the stats the scaling params name, with no unit type.
        pub fn load_stats(world: &mut World) {
            let rules = scaling_stats().map(|stat| (stat, StatRule::default()));
            Stats::load_rules(world, &BTreeMap::from(rules));
        }

        pub fn cast(world: &mut World, id: StableId, target: ActionTarget) {
            Self::casts(world, &[(id, target)]);
        }

        /// Runs a tick in which each unit casts its first slot's ability at its target, as an order
        /// would make it.
        pub fn casts(world: &mut World, casts: &[(StableId, ActionTarget)]) {
            for &(id, target) in casts {
                let entity = world.unit_entity(id);
                ProgressDues::change(world, id, entity, |progress, dues| {
                    progress.order(0, target, dues);
                })
                .expect("a caster has its progress");
            }
            world.step();
        }

        pub fn pool(world: &World, id: StableId) -> i64 {
            Self::pool_of(world, id, MANA)
        }

        pub fn pool_of(world: &World, id: StableId, pool: PoolId) -> i64 {
            world
                .part::<Pools>(id)
                .current(pool)
                .unwrap()
                .to_int()
                .expect("a whole amount")
        }

        pub fn slot(world: &World, id: StableId) -> ActionSlot {
            world.part::<ActionSlots>(id).slot(0).unwrap()
        }

        pub fn time(world: &World, id: StableId) -> SlotTime {
            world.part::<SlotTimes>(id).slot(0).unwrap()
        }

        pub fn casting(world: &World, id: StableId) -> Option<InProgress> {
            let entity = world.unit_entity(id);
            let progress = world.get::<ActionProgress>(entity).unwrap();
            progress
                .in_progress()
                .filter(|underway| matches!(underway, InProgress::Order { .. }))
        }

        /// Takes the tick's failed calls, which a test that makes them expects.
        pub fn failed_calls(world: &mut World) -> Vec<FailedCall> {
            world.resource_mut::<ScriptFailures>().take_calls()
        }

        /// Gives `id` the modifier `name` from itself.
        pub fn give(world: &mut World, id: StableId, name: &str) {
            Self::give_from(world, id, id, name);
        }

        /// Gives `id` the modifier `name` of package 0, from `source`.
        pub fn give_from(world: &mut World, id: StableId, source: StableId, name: &str) {
            let modifier = Stats::modifier(world, PackageIndex::MODE, name).unwrap();
            Stats::give_modifier(world, id, modifier, Applier::from_unit(source));
        }

        /// Takes each failed call of the tick: the unit it ran for and its hook.
        pub fn calls(world: &mut World) -> Vec<(StableId, Hook)> {
            let failures = Self::failed_calls(world).into_iter();
            failures
                .map(|failure| (failure.id.unwrap(), failure.hook))
                .collect()
        }

        /// The shield of `id`'s `mark` from `source`, if it carries one.
        pub fn mark(world: &World, id: StableId, source: StableId) -> Option<Num> {
            let mark = Stats::modifier(world, PackageIndex::MODE, "mark").unwrap();
            let entity = world.unit_entity(id);
            let modifiers = world.get::<Modifiers>(entity).unwrap();
            let clocks = world.get::<ModifierClocks>(entity).unwrap();
            modifiers.get(mark, Some(source))?;
            clocks.shield_of(modifiers, mark, Some(source))
        }
    }
}
