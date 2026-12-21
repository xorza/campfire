//! The `stats` capability: a unit type's stats and how they grow by level, the rules the mode
//! declares for them, and each unit's stats derived from its type and level.

// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]
#![expect(
    clippy::type_complexity,
    reason = "a Bevy query names its data and its filters in one type"
)]

use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use bevy_ecs::world::World;
use campfire_actions::ActionsSystems;
use campfire_declarations::{
    ById, ClientForm, Declarations, InstallCx, Module, ModuleSystems, NamedScripts, ServerForm,
    SetPlace, StateFields,
};
use campfire_math::Num;
use campfire_players::{Player, PlayersSystems};
use campfire_script::{ApiVersion, Status};
use campfire_sim::{Capability, MatchRate, SimEdgeSystems, SimSystems, SimWorld, StableId};
use campfire_units::{
    BodyUnit, Dead, DeclaredTags, Due, Owner, PoolId, SpawnCallbacks, StatId, UnitGrid, UnitSteps,
    UnitsSystems, UnitsWorld,
};
use campfire_values::{ActionId, ModifierId, Rank, UnitType};

use crate::action_params::ActionParams;
use crate::action_passives::ActionPassives;
use crate::given_params::GivenParams;
use crate::modifier_adds::HeldModifierAdds;
use crate::modifier_carriers::ModifierCarriers;
use crate::modifier_cues::{ModifierCues, ModifierExpiry, ModifierStart};
use crate::modifier_intervals::{IntervalDue, OnInterval};
use crate::player_given::PlayerGiven;
use crate::player_grants::PlayerGrants;
use crate::stats_column::RowReads;
use crate::stats_effect::StatsEffect;
use crate::upgrade_grants::UpgradeGrants;

mod action_params;
mod action_passives;
mod application;
mod applier;
mod applier_param;
mod carried_mut;
mod error;
mod given_params;
mod grant_pass;
mod grants;
mod held_modifiers;
mod held_pass;
mod instance;
mod interval;
mod interval_action_data;
mod interval_revival;
mod level;
mod level_raised;
mod life_pool;
mod lifetime;
mod live_carriers;
mod live_param;
mod mode_pools_data;
mod mode_stats_data;
mod modifier_actions;
mod modifier_adds;
mod modifier_appliers;
mod modifier_book;
mod modifier_carriers;
mod modifier_cues;
mod modifier_data;
mod modifier_dues;
mod modifier_effect_data;
mod modifier_ends;
mod modifier_events;
mod modifier_handle;
mod modifier_hooks;
mod modifier_intervals;
mod modifier_param_table;
mod modifier_params;
mod modifier_spec;
mod modifier_ways;
mod modifiers;
mod modifiers_data;
mod move_speed_cap;
mod param_book;
mod param_read;
mod param_source;
mod param_table;
mod passive_data;
mod player_given;
mod player_grants;
mod player_modifiers;
mod player_type_stats;
mod pool_book;
mod pool_data;
mod pools;
mod projection;
mod purge_effect_data;
mod purged;
mod refresh;
mod refresh_scratch;
mod restore_effect_data;
mod start_action_data;
mod stat_book;
mod stat_books;
mod stat_change;
mod stat_graph;
mod stat_op;
mod stat_rule;
mod stat_totals;
mod stats_api;
mod stats_call;
mod stats_column;
mod stats_data;
mod stats_effect;
mod stats_world;
mod type_passive;
mod type_pools;
mod type_pools_data;
mod type_upgrades;
mod unit_pools;
mod unit_stats;
mod upgrade_grants;
mod upgrades_data;

pub use crate::application::{Application, NewInstance};
pub use crate::applier::Applier;
pub use crate::applier_param::ApplierParam;
pub use crate::carried_mut::CarriedMut;
pub use crate::error::{
    AppliedError, EdgeError, ModifierActionError, ModifierDataError, ModifierError,
    ModifierProblem, SpecError, StatGraphError, StatsRefusal, UnitStartError, Way,
};
pub use crate::grant_pass::GrantPass;
pub use crate::grants::{
    Grant, GrantChange, GrantFrom, Grants, GrantsIter, UnitGrants, UnitRun, Wanted,
};
pub use crate::held_modifiers::{Held, HeldModifiers};
pub use crate::held_pass::HeldPass;
pub use crate::instance::{Instance, StackEnd, StatShare};
pub use crate::interval::Interval;
pub use crate::interval_action_data::IntervalActionData;
pub use crate::interval_revival::IntervalRevival;
pub use crate::level::Level;
pub use crate::level_raised::LevelRaised;
pub use crate::life_pool::LifePool;
pub use crate::lifetime::{Ends, Hold, Lifetime};
pub use crate::live_carriers::LiveCarriers;
pub use crate::live_param::{LiveParam, ParamOrigin};
pub use crate::mode_pools_data::ModePoolsData;
pub use crate::mode_stats_data::ModeStatsData;
pub use crate::modifier_actions::ModifierActions;
pub use crate::modifier_appliers::ModifierAppliers;
pub use crate::modifier_book::{ModifierBook, ModifierEntry, ModifierLoad, PackageModifier};
pub use crate::modifier_data::{AuraData, HeldSources, ModifierData, Reapply};
pub use crate::modifier_effect_data::ModifierEffectData;
pub use crate::modifier_ends::ModifierEnds;
pub use crate::modifier_events::ModifierEvents;
pub use crate::modifier_handle::{HandleData, HandleOf, HandleSetup, ModifierHandle};
pub use crate::modifier_hooks::{ModifierHook, ModifierHooks};
pub use crate::modifier_intervals::ModifierIntervals;
pub use crate::modifier_param_table::ModifierParamTable;
pub use crate::modifier_params::ModifierParams;
pub use crate::modifier_spec::{
    AuraSpec, ModifierSpec, ParamPlace, SpecChange, SpecNames, SpecNumber, SpecTime,
};
pub use crate::modifier_ways::ModifierWays;
pub use crate::modifiers::modifier_clocks::{ModifierClock, ModifierClocks, ShieldSpent};
pub use crate::modifiers::{Absorbed, Carried, Modifiers, Touched};
pub use crate::modifiers_data::ModifiersData;
pub use crate::move_speed_cap::MoveSpeedCap;
pub use crate::param_book::{ParamBook, ParamTables};
pub use crate::param_source::ParamSource;
pub use crate::param_table::ParamTable;
pub use crate::passive_data::PassiveData;
pub use crate::player_modifiers::PlayerModifiers;
pub use crate::player_type_stats::PlayerTypeStats;
pub use crate::pool_book::{PoolBook, PoolStats};
pub use crate::pool_data::PoolData;
pub use crate::pools::Pools;
pub use crate::projection::{Affects, Projection};
pub use crate::purge_effect_data::PurgeEffectData;
pub use crate::refresh::Refresh;
pub use crate::restore_effect_data::RestoreEffectData;
pub use crate::start_action_data::StartActionData;
pub use crate::stat_book::StatBook;
pub use crate::stat_change::StatChange;
pub use crate::stat_graph::StatGraph;
pub use crate::stat_op::StatOp;
pub use crate::stat_rule::StatRule;
pub use crate::stat_totals::StatTotals;
pub use crate::stats_api::StatsApi;
pub use crate::stats_call::StatsCall;
pub use crate::stats_column::StatsColumn;
pub use crate::stats_data::{StatValue, StatsData};
pub use crate::stats_world::StatsWorld;
pub use crate::type_passive::TypePassive;
pub use crate::type_pools::TypePools;
pub use crate::type_pools_data::TypePoolsData;
pub use crate::type_upgrades::{TypeUpgrade, TypeUpgrades, UpgradeLasts, UpgradeTest};
pub use crate::unit_pools::{PoolMeters, PoolMetersMut, UnitPools, UnitPoolsReadOnly};
pub use crate::unit_stats::UnitStats;
pub use crate::upgrades_data::{UpgradeData, UpgradesData};

/// The `stats` capability.
#[derive(Debug)]
pub struct Stats;

/// The steps of `stats`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatsSystems {
    /// The modifiers and stacks that hold no longer end.
    Expire,
    /// The living units' pools regenerate.
    Regenerate,
    /// Once the tick's orders and trades are in: the grants the sources pushed apply.
    GrantAtInputs,
    /// Once the attacks going off paid their toggles and before they strike: the grants the
    /// sources pushed apply.
    GrantAtStrike,
    /// Modifiers' intervals come.
    Interval,
    /// Once the tick's damage is dealt and before units die: the grants the sources pushed apply.
    GrantAtResolve,
    /// The grants the sources pushed apply.
    GrantAtEnd,
    /// The modifiers that started since the intervals' run of the starts cast their start
    /// actions, so a modifier that starts in a tick acts in it.
    Start,
    /// After the tick's deaths: the dead units' modifiers end.
    ClearDead,
    /// Auras, players and `HeldModifiers` hold their modifiers.
    Hold,
    /// In its gap: every unit whose level or modifiers changed, or that is new, derives its stats
    /// and states again.
    Refresh(SimEdgeSystems),
}

impl StatsSystems {
    /// The steps in the stages.
    const STEPS: [Self; 10] = [
        Self::Expire,
        Self::Regenerate,
        Self::GrantAtInputs,
        Self::GrantAtStrike,
        Self::Interval,
        Self::GrantAtResolve,
        Self::GrantAtEnd,
        Self::Start,
        Self::ClearDead,
        Self::Hold,
    ];

    /// The steps in the stages, then a refresh in each gap, `SimEdgeSystems::Start` first.
    const ALL: [Self; Self::STEPS.len() + 1 + SimSystems::ALL.len()] = {
        let steps = Self::STEPS.len();
        let mut all =
            [Self::Refresh(SimEdgeSystems::Start); Self::STEPS.len() + 1 + SimSystems::ALL.len()];
        let mut at = 0;
        while at < steps {
            all[at] = Self::STEPS[at];
            at += 1;
        }
        let mut stage = 0;
        while stage < SimSystems::ALL.len() {
            all[steps + 1 + stage] = Self::Refresh(SimEdgeSystems::After(SimSystems::ALL[stage]));
            stage += 1;
        }
        all
    };
}

impl ModuleSystems for StatsSystems {
    const ALL: &'static [Self] = &Self::ALL;

    fn place(self) -> SetPlace {
        let stage = SetPlace::stage;
        match self {
            Self::Expire | Self::Regenerate => SetPlace::at(UnitsSystems::Begin),
            Self::GrantAtInputs => stage(SimSystems::Inputs).after(ActionsSystems::HoldAtInputs),
            Self::GrantAtStrike => {
                (stage(SimSystems::Hit).after(ActionsSystems::Pay)).before(ActionsSystems::Strike)
            }
            Self::Interval => stage(SimSystems::Hit).after(ActionsSystems::Land),
            Self::GrantAtResolve => stage(SimSystems::Resolve).after(ActionsSystems::Resolve),
            Self::ClearDead => stage(SimSystems::Resolve).after(Self::GrantAtResolve),
            Self::Hold => stage(SimSystems::Resolve).after(Self::ClearDead),
            Self::GrantAtEnd => stage(SimSystems::Vision).before(UnitsSystems::End),
            Self::Start => {
                (stage(SimSystems::Vision).after(Self::GrantAtEnd)).before(UnitsSystems::End)
            }
            // After the units turn toward the ways the acts asked, which read the turn steps it
            // refreshes.
            Self::Refresh(edge @ SimEdgeSystems::After(SimSystems::Act)) => {
                SetPlace::gap(edge).after(UnitsSystems::Face)
            }
            // Before the tick's selects, which pass over a unit its tags make unselectable.
            Self::Refresh(edge @ SimEdgeSystems::Start) => {
                SetPlace::gap(edge).before(PlayersSystems::Select)
            }
            Self::Refresh(edge) => SetPlace::gap(edge),
        }
    }
}

impl Module for Stats {
    const CAPABILITY: Option<Capability> = Some(Capability::Stats);
    const NEEDS: &'static [Capability] = &[];
    const USES: &'static [Capability] = &[];
    type Systems = StatsSystems;

    fn declare<D: Declarations>(d: &mut D) {
        d.timed::<ActionPassives>();
        d.timed::<Modifiers>();
        d.timed::<ModifierClocks>();
        d.scratch::<Due<IntervalDue>>();
        d.resource::<ModifierCues<ModifierStart>>();
        d.resource::<ModifierCues<ModifierExpiry>>();
        d.section::<ModifiersData>();
        d.section::<TypePoolsData>();
        d.section::<StatsData>();
        d.section::<PassiveData>();
        d.section::<UpgradesData>();
        d.section::<ModeStatsData>();
        d.section::<ModePoolsData>();
        d.removals::<Dead>();
        d.removals::<Modifiers>();
        d.removals::<Owner>();
        d.component::<PlayerModifiers>();
        d.component::<Level>();
        d.component::<Modifiers>();
        d.component::<ModifierClocks>();
        d.component::<Pools>();
        d.scratch::<HeldModifiers>();
        d.scratch::<HeldModifierAdds>();
        d.scratch::<Grants>();
        d.cache::<ModifierCarriers>();
        d.cache::<LiveCarriers>();
        d.cache::<PlayerGiven>();
        d.derived::<UnitStats>();
        d.part::<Player, PlayerModifiers>(|_| Some(PlayerModifiers::default()));
        d.non_send::<ModifierEvents>(|world, role| Some(ModifierEvents::install(world, role)));
        d.rule(ModifiersData::rule);
        d.extend::<StateFields>(ModifiersData::state_fields);
        d.extend::<DeclaredTags>(ModifiersData::granted_tags);
        d.book::<ModifierBook>(ModifierBook::build);
        d.book::<ParamBook>(ActionParams::book);
        d.listed::<ModifierEffectData>();
        d.listed::<PurgeEffectData>();
        d.listed::<RestoreEffectData>();
        d.listed::<IntervalActionData>();
        d.listed::<StartActionData>();
        d.book::<ById<ModifierId, ModifierActions>>(ModifierActions::book);
        d.rule(ModifierActions::rule);
        d.fact::<ModifierAppliers>(ModifierAppliers::build);
        d.fact::<ModifierWays>(ModifierWays::build);
        d.rule(PassiveData::rule);
        d.rule(ModifierWays::rule);
        d.extend::<StatGraph>(ModifierWays::stat_edges);
        d.extend::<NamedScripts>(ModifierWays::named_scripts);
        d.names::<ModifierId>(ModifierBook::name_table);
        d.fact::<ModifierParamTable>(ModifierParamTable::build);
        d.fact::<StatGraph>(StatGraph::build);
        d.rule(StatGraph::rule);
        d.book::<StatBook>(StatBook::build);
        d.names::<StatId>(StatBook::name_table);
        d.fact::<UnitSteps>(StatBook::unit_steps);
        d.names::<PoolId>(ModePoolsData::names);
        d.rule(ModePoolsData::rule);
        d.book::<PoolBook>(PoolBook::build);
        d.fact::<TypePools>(TypePools::build);
        d.rule(TypePools::rule);
        d.column::<StatsColumn, RowReads>(StatsColumn::fill_row);
        d.call_params::<StatsCall>();
        d.api(StatsApi::register);
        d.hook::<OnInterval>(Status::Runs(ApiVersion::FIRST));
        d.book::<ById<UnitType, Pools>>(TypePools::pools);
        d.book::<ById<UnitType, TypePassive>>(TypePassive::book);
        d.book::<ById<UnitType, TypeUpgrades>>(TypeUpgrades::book);
        d.callback::<SpawnCallbacks>(Capability::Stats, TypePassive::grant);
        d.part::<BodyUnit, Level>(|_| Some(Level::default()));
        d.observer(Level::raise);
        d.part::<BodyUnit, Modifiers>(|_| Some(Modifiers::default()));
        d.part::<BodyUnit, ModifierClocks>(|_| Some(ModifierClocks::default()));
        d.part::<BodyUnit, Pools>(|at| at.of_type::<Pools>().copied());
    }

    /// Adds stats to a match: in `SimEdgeSystems::Start` and in the `SimEdgeSystems::After` of each
    /// stage, every unit whose level or modifiers changed, or that is new, has its stats and states
    /// derived again, and the components that hold their effect follow them; as each tick starts,
    /// the living units' pools regenerate. The grants the sources push apply as each tick starts,
    /// before attacks strike, before units die and as the tick ends. With no stat book, as before a
    /// mode loads one, nothing changes. The modifiers' expire and start actions run as the
    /// intervals come, and the start actions again once the tick's last grants applied.
    /// The regen, the starts and the intervals install only in a match whose pools and modifiers
    /// have them (02-engine-core.md, Books before the install).
    fn install(cx: &mut InstallCx<'_, Self::Systems>) {
        let regenerates = cx.book::<PoolBook>().is_some_and(PoolBook::regenerates);
        let intervals = cx
            .book::<ModifierBook>()
            .is_some_and(ModifierBook::has_intervals);
        let starts = cx
            .book::<ModifierBook>()
            .is_some_and(ModifierBook::has_starts);
        let expiries = cx
            .book::<ModifierBook>()
            .is_some_and(ModifierBook::has_expiries);
        cx.add(StatsSystems::Expire, ModifierEnds::expire_modifiers);
        if regenerates {
            cx.add(StatsSystems::Regenerate, Refresh::regenerate);
        }
        // The actions' passives and holds push their grants right before each pass applies them.
        for set in [
            StatsSystems::GrantAtInputs,
            StatsSystems::GrantAtStrike,
            StatsSystems::GrantAtEnd,
        ] {
            cx.add(
                set,
                (ActionPassives::want, TypePassive::want, GrantPass::run).chain(),
            );
        }
        // The carriers are kept again right before the player grants read the givers among them,
        // so a giver that came this tick gives its player modifier in it.
        cx.add(
            StatsSystems::GrantAtResolve,
            (
                ActionPassives::want,
                TypePassive::want,
                ModifierCarriers::track,
                PlayerGrants::want,
                UpgradeGrants::want,
                GrantPass::run,
            )
                .chain(),
        );
        cx.add(StatsSystems::ClearDead, ModifierEnds::clear_dead_modifiers);
        if starts {
            // A start comes before the intervals, so a start action acts before its instance's
            // first interval, and after the expiries, so a chain's next instance, which an expire
            // action applies, starts in the tick its last ends; the starts run again once the
            // tick's last grants applied.
            let counted = ModifierIntervals::count_intervals;
            let expired = ModifierCues::<ModifierExpiry>::run;
            cx.scripted(
                StatsSystems::Interval,
                ModifierCues::<ModifierStart>::run
                    .after(expired)
                    .before(counted),
            );
            cx.scripted(StatsSystems::Start, ModifierCues::<ModifierStart>::run);
            let expired = ModifierCues::<ModifierExpiry>::clear;
            cx.unscripted(
                StatsSystems::Interval,
                ModifierCues::<ModifierStart>::clear
                    .after(expired)
                    .before(counted),
            );
            cx.unscripted(StatsSystems::Start, ModifierCues::<ModifierStart>::clear);
        }
        if expiries {
            let counted = ModifierIntervals::count_intervals;
            cx.scripted(
                StatsSystems::Interval,
                ModifierCues::<ModifierExpiry>::run.before(counted),
            );
            cx.unscripted(
                StatsSystems::Interval,
                ModifierCues::<ModifierExpiry>::clear.before(counted),
            );
        }
        if intervals {
            cx.add(StatsSystems::Interval, ModifierIntervals::count_intervals);
            cx.scripted(
                StatsSystems::Interval,
                ModifierIntervals::run_intervals.after(ModifierIntervals::count_intervals),
            );
        }
        cx.by_role(
            StatsSystems::Hold,
            (
                ModifierCarriers::track,
                UnitGrid::before_reading(HeldPass::run::<ServerForm>),
            )
                .chain(),
            (
                ModifierCarriers::track,
                UnitGrid::before_reading(HeldPass::run::<ClientForm>),
            )
                .chain(),
        );
        for set in StatsSystems::ALL {
            if let StatsSystems::Refresh(_) = set {
                cx.add(set, Refresh::run);
            }
        }
    }
}

impl Stats {
    /// Applies modifier `id` to unit `target` from `source`, for its side as it is now, as
    /// `apply_by` applies it.
    pub fn apply(world: &mut World, target: StableId, id: ModifierId, source: Option<StableId>) {
        let side = source.and_then(|source| world.allegiance_of(source));
        Self::apply_by(world, target, id, Applier::own(source, side));
    }

    /// Applies modifier `id` to unit `target` by `applier`, for its own duration, as a script's
    /// `add_modifier` of no duration applies one: what an object research gives its producer
    /// (04-capabilities/production.md, Research is an action kind of production), and what a
    /// damage gives its struck target, from its source, gone or not, for the side it was dealt
    /// for (04-capabilities/combat.md, A struck unit holds a modifier for a time;
    /// 04-capabilities/stats.md, A gone source's side acts through the carrier).
    pub fn apply_by(world: &mut World, target: StableId, id: ModifierId, applier: Applier) {
        let add = StatsEffect::Add {
            target,
            id,
            duration: None,
            given: GivenParams::NONE,
        };
        add.apply_world(world, applier);
    }

    /// Restores `amount` of unit `id`'s `pool`, unscaled, when the unit lives: it is not dead, and
    /// its life, if it has one, is above zero, as a unit with no life lives until it dies.
    pub fn restore(world: &mut World, id: StableId, pool: PoolId, amount: Num) {
        if amount > Num::ZERO {
            Self::with_living_pools(world, id, |pools| pools.add(pool, amount));
        }
    }

    /// Runs `change` on unit `id`'s pools, when it lives, as `restore` says.
    pub(crate) fn with_living_pools(
        world: &mut World,
        id: StableId,
        change: impl FnOnce(&mut PoolMetersMut<'_>),
    ) {
        let Some(entity) = world.entity_of(id) else {
            return;
        };
        let life = world.life_pool();
        let mut unit = world.entity_mut(entity);
        if let Ok(pools) = unit.get_components_mut::<UnitPools>()
            && pools.lives()
        {
            change(&mut pools.of(life));
        }
    }

    /// Lets go of the modifier unit `id` holds for good by each upgrade of its type that stays
    /// and that one of `purged` triggers, the modifiers a purge just ended the application of on
    /// it, so the upgrade runs again once met (04-capabilities/stats.md, A purge of a trigger lets
    /// its upgrades run again).
    pub(crate) fn reset_upgrades(world: &mut World, id: StableId, purged: &[ModifierId]) {
        if purged.is_empty() {
            return;
        }
        let Some(entity) = world.entity_of(id) else {
            return;
        };
        let Some(&unit_type) = world.get::<UnitType>(entity) else {
            return;
        };
        let book = world.resource::<ById<UnitType, TypeUpgrades>>();
        let Some(upgrades) = book.get(unit_type) else {
            return;
        };
        let reset: Vec<ModifierId> = upgrades.reset_by(purged).collect();
        CarriedMut::with(world, entity, |carried| {
            for modifier in reset {
                carried.release(modifier, None, Hold::Kept);
            }
        });
    }

    /// `has_way` of the match's books at its rate.
    pub fn modifier_has_way(
        world: &World,
        id: ModifierId,
        action: Option<ActionId>,
        rank: Rank,
    ) -> bool {
        let (book, params) = (
            world.resource::<ModifierBook>(),
            world.resource::<ParamBook>(),
        );
        book.has_way(id, action, rank, params, *world.resource::<MatchRate>())
    }
}

#[cfg(feature = "internals")]
pub mod internals {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use bevy_ecs::world::World;
    use campfire_common::DeclaredName;
    use campfire_declarations::internals::BookLoad;
    use campfire_math::Num;
    use campfire_script::ScriptId;
    use campfire_sim::internals::SimWorldInternals;
    use campfire_sim::{MatchRate, SimWorld, StableId};
    use campfire_units::{Life, ScriptBook, StatId, UnitTypeBook, Units};
    use campfire_values::{
        ActionId, ModifierId, NameId, Names, PackageIndex, Param, Rank, Stat, TagSet, UnitType,
    };

    use crate::Stats;
    use crate::applier::Applier;
    use crate::carried_mut::CarriedMut;
    use crate::given_params::GivenParams;
    use crate::modifier_book::{ModifierBook, ModifierLoad, PackageModifier};
    use crate::modifier_data::ModifierData;
    use crate::modifiers::Modifiers;
    use crate::param_book::ParamBook;
    use crate::purged::Purged;
    use crate::stat_book::StatBook;
    use crate::stat_op::StatOp;
    use crate::stat_rule::StatRule;
    use crate::stats_effect::StatsEffect;
    use crate::unit_stats::UnitStats;

    impl Stats {
        /// The modifier `name` of `package`, as the match loaded it.
        pub fn modifier(world: &World, package: PackageIndex, name: &str) -> Option<ModifierId> {
            world
                .resource::<ModifierBook>()
                .names()
                .named((package, name))
        }

        /// Gives `target` the modifier `id` as `applier` applies it, as an application in the
        /// running tick would.
        pub fn give_modifier(
            world: &mut World,
            target: StableId,
            id: ModifierId,
            applier: Applier,
        ) {
            let add = StatsEffect::Add {
                target,
                id,
                duration: None,
                given: GivenParams::NONE,
            };
            add.apply_world(world, applier);
        }

        /// Ends the instance of the modifier `id` from `source` on `carrier`, as a removal in the
        /// running tick would.
        pub fn take_modifier(
            world: &mut World,
            carrier: StableId,
            id: ModifierId,
            source: Option<StableId>,
        ) {
            CarriedMut::with_unit(world, carrier, |carried| carried.remove(id, source));
        }

        /// Purges the modifier `id` from `carrier`, as a listed `purge = { modifier }` in the
        /// running tick would.
        pub fn purge_modifier(world: &mut World, carrier: StableId, id: ModifierId) {
            let purge = StatsEffect::Purge {
                carrier,
                ends: Purged::Modifier(id),
            };
            let applier = Applier {
                source: None,
                action: None,
                rank: Rank::FIRST,
                hold: None,
                side: None,
            };
            purge.apply_world(world, applier);
        }

        /// The modifiers `id` carries, each with its source, in their order.
        pub fn carried_modifiers(
            world: &World,
            id: StableId,
        ) -> Vec<(ModifierId, Option<StableId>)> {
            let entity = world.entity_of(id).expect("a unit of the match");
            world
                .get::<Modifiers>(entity)
                .into_iter()
                .flat_map(Modifiers::iter)
                .map(|instance| (instance.id, instance.source))
                .collect()
        }
    }

    impl Stats {
        /// The value of `stat` of unit `id`, as its modifiers left it; none when the mode
        /// declares no such stat.
        pub fn value(world: &World, id: StableId, stat: &Stat) -> Option<Num> {
            let stat = world.resource::<StatBook>().named(stat)?;
            let entity = world.entity_of(id).expect("a unit of the match");
            let stats = world.get::<UnitStats>(entity).expect("a unit's stats");
            Some(stats.values()[stat.index()])
        }

        /// The life unit `id` has left, a whole amount.
        pub fn health(world: &World, id: StableId) -> i64 {
            world
                .part::<Life>(id)
                .current()
                .to_int()
                .expect("a whole amount of life")
        }

        /// Adds to the match's books a modifier of no params, script, times or state that changes
        /// each stat of `changes` by its op, by a value its instances hold, and grants `tags`:
        /// what a test's instances are instances of. Its id, after every modifier before it.
        pub fn push_modifier_changes(
            world: &mut World,
            changes: &[(StatId, StatOp)],
            tags: TagSet,
        ) -> ModifierId {
            let id = ModifierBook::amend(world, |_, book| book.push_changes(changes, tags));
            ModifierBook::share_table(world, |book| Arc::clone(book.names()));
            Self::load_modifier_params(world, id, &BTreeMap::new(), |_| StatId::new(0));
            id
        }

        /// Loads `data` as the modifier `name` of `package`: 0 the mode, then each package it
        /// depends on, in its manifest's order, with its compiled `script` exactly when its data
        /// names one. Modifiers load by package, then name.
        pub fn load_modifier(
            world: &mut World,
            package: PackageIndex,
            name: &str,
            data: &ModifierData,
            script: Option<ScriptId>,
        ) {
            let name = DeclaredName::new(name).expect("a modifier's name is a name");
            // A test's package names no tag before its modifiers, as a mode's does.
            let tags = world.resource::<UnitTypeBook>().tags();
            let new = data
                .tags
                .iter()
                .any(|tag| tags.named(tag.as_str()).is_none());
            if new {
                Units::declare_tags(world, data.tags.iter().map(DeclaredName::as_str));
            }
            ModifierBook::amend(world, |world, book| {
                let tags = world.resource::<UnitTypeBook>().tags();
                // A match that runs no scripts holds no script book, and its modifiers none.
                let none = ScriptBook::default();
                let scripts = world.get_resource::<ScriptBook>().unwrap_or(&none);
                let places = Self::stat_places(world, data.stats.keys());
                let load = ModifierLoad {
                    scripts,
                    tags,
                    stat: |stat: &Stat| Ok(places[stat]),
                    tick_rate: *world.resource::<MatchRate>(),
                };
                let modifier = PackageModifier {
                    name: &name,
                    data,
                    script,
                };
                book.load(load, package, &[modifier])
                    .expect("a test's modifier loads");
            });
            ModifierBook::share_table(world, |book| Arc::clone(book.names()));
            let book = world.resource::<ModifierBook>();
            let id = book
                .names()
                .named((package, name.as_str()))
                .expect("the modifier loaded");
            let places = Self::stat_places(world, data.params.values().flat_map(Param::stats));
            Self::load_modifier_params(world, id, &data.params, |stat| places[stat]);
        }

        /// Gives a match with no mode the stat book `book`, with no pool stats; the pools its
        /// scripts name stay named.
        pub fn load_book(world: &mut World, book: StatBook) {
            book.load_into(world);
            StatBook::share_names(world);
        }

        /// Gives `unit_type` `values` at level 1 in the match's stat book, by the stats' places,
        /// as its `stats` section would.
        pub fn give_type_stats(world: &mut World, unit_type: UnitType, values: &[Num]) {
            StatBook::amend(world, |_, book| book.add_base(unit_type, values));
        }

        /// Gives a match with no mode the stat book of `rules`, with no unit type and no pool
        /// stats; the pools its scripts name stay named.
        pub fn load_rules(world: &mut World, rules: &BTreeMap<Stat, StatRule>) {
            Self::load_book(world, StatBook::new(rules, Num::MAX));
        }

        /// Adds the params of `action`, the one the match's action book loaded last, each stat at
        /// its place `stat` gives.
        pub fn load_action_params(
            world: &mut World,
            action: ActionId,
            params: &BTreeMap<DeclaredName, Param>,
            stat: impl Fn(&Stat) -> StatId,
        ) {
            let run = ParamBook::amend(world, |_, book| book.push_action(params, stat));
            assert_eq!(run, action.index(), "one run of params per action");
            Self::resolve_appliers(world);
        }

        /// Adds the params of `modifier`, the one the match's modifier book loaded last, each stat
        /// at its place `stat` gives.
        pub(crate) fn load_modifier_params(
            world: &mut World,
            modifier: ModifierId,
            params: &BTreeMap<DeclaredName, Param>,
            stat: impl Fn(&Stat) -> StatId,
        ) {
            let run = ParamBook::amend(world, |_, book| book.push_modifier(params, stat));
            assert_eq!(run, modifier.index(), "one run of params per modifier");
            Self::resolve_appliers(world);
        }

        /// Resolves the params the match's modifiers read from their abilities in each action's
        /// params again; a world with no modifier book has none.
        fn resolve_appliers(world: &mut World) {
            ParamBook::amend(world, |world, params| {
                let none = Names::default();
                let appliers = world
                    .get_resource::<ModifierBook>()
                    .map_or(&none, ModifierBook::appliers);
                params.resolve(appliers);
            });
        }

        /// The place of each of `stats` in the match's book, which a world that names no stat
        /// need not have.
        pub fn stat_places<'s>(
            world: &World,
            stats: impl IntoIterator<Item = &'s Stat>,
        ) -> BTreeMap<&'s Stat, StatId> {
            stats
                .into_iter()
                .map(|stat| {
                    let book = world.resource::<StatBook>();
                    (stat, book.named(stat).expect("a test names its stats"))
                })
                .collect()
        }
    }
}
