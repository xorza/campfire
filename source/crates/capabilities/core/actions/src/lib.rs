//! Actions: the slots a unit holds, the casts it starts from them, and what a cast costs and
//! spends.

// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]
#![expect(
    clippy::type_complexity,
    reason = "a Bevy query names its data and its filters in one type"
)]

use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_ecs::schedule::SystemSet;
use bevy_ecs::schedule::common_conditions::any_with_component;
use campfire_common::EnumAll;
use campfire_declarations::{
    ById, Declarations, InstallCx, Module, ModuleSystems, NameChecks, NamedScripts, NamedTexts,
    SetPlace,
};
use campfire_players::Player;
use campfire_sim::{Capability, SimSystems, SimTick};
use campfire_units::{BodyUnit, Dead, Owner, Unfinished, UnitsSystems};
use campfire_values::{ActionId, UnitType};

use crate::action_load::ActionLoad;
use crate::actions_api::ActionsApi;
use crate::actions_column::RowReads;
use crate::holds::{Charges, Holds};
use crate::player_bars::StartBarBook;

mod action;
mod action_book;
mod action_call;
mod action_cooldown;
mod action_data;
mod action_keys;
mod action_kind;
mod action_load;
mod action_names;
mod action_parts;
mod action_range;
mod action_ranks;
mod action_rules;
mod action_slots;
mod action_target;
mod actions_api;
mod actions_column;
mod actions_data;
mod actions_effect;
mod amount;
mod attack_aim;
mod cast_spends;
mod channel_call;
mod channel_pay;
mod checked_action;
mod cooldown_holder;
mod cooldowns;
mod cost_target;
mod cut;
mod delivery;
mod delivery_section;
mod effect_list_book;
mod effect_names;
mod end_tethered_effect_data;
mod error;
mod fan;
mod first_effect_data;
mod holds;
mod in_progress;
mod kind_section;
mod kind_takes;
mod launch_id;
mod list_hook;
mod listed_effect;
mod lists_of;
mod loaded_action;
mod loadout_ranks;
mod mode_reach_data;
mod nearest_effect_data;
mod needed_level;
mod payer;
mod pipeline_field;
mod planned_effect;
mod player_bars;
mod player_cooldowns;
mod price;
mod public_timers;
mod purse;
mod range_bonus;
mod range_field;
mod range_fit;
mod rank_toggle;
mod rank_values;
mod reach_book;
mod reach_from;
mod reached;
mod remove_effect_data;
mod replace_effect_data;
mod shot_damage;
mod shots;
mod slot_aim;
mod slot_claims;
mod slot_kind;
mod slot_kind_book;
mod slot_kind_data;
mod slot_kinds;
mod spawn_effect_data;
mod spawn_level;
mod spawn_scatter;
mod targeting;
mod targets;
mod tethered_end;
mod turret_mount;
mod type_slots_data;
mod unslotted_cast;

pub use crate::action::{Action, Aim, Passive};
pub use crate::action_book::{ActionBook, ActionsNamed, PackageAction};
pub use crate::action_call::{ActionCall, DueCast, ResolvedCast, StartedOrder};
pub use crate::action_cooldown::{ActionCooldown, PlayerCooling, SlotCooling};
pub use crate::action_data::ActionData;
pub use crate::action_keys::{
    ActionKeys, ActionPassiveData, ChannelData, ChannelPaysData, ChargeUpData, ChargesData,
    SecondCost, ShareCost, Toggle,
};
pub use crate::action_kind::{ActionKind, UnslottedAim};
pub use crate::action_names::ActionNames;
pub use crate::action_parts::ActionParts;
pub use crate::action_range::ActionRange;
pub use crate::action_ranks::ActionRanks;
pub use crate::action_slots::action_progress::ActionProgress;
pub use crate::action_slots::action_progress::attack_target::{AttackTarget, TargetSource};
pub use crate::action_slots::action_progress::pre_attack::PreAttack;
pub use crate::action_slots::action_progress::progress_dues::{
    AttackTargets, ChannelSteps, OrderSteps, ProgressDues, ProgressIndexes, ResolveKind, Resolves,
};
pub use crate::action_slots::caster::Caster;
pub use crate::action_slots::slot_times::{
    ActionCheck, CheckRank, SlotCharges, SlotTime, SlotTimes, StartChecked, StartFrom,
};
pub use crate::action_slots::slots_mut::{SlotsMut, SlotsMutItem};
pub use crate::action_slots::timed_slots::TimedSlots;
pub use crate::action_slots::use_group::UseGroup;
pub use crate::action_slots::{ActionSlot, ActionSlots, TargetTest};
pub use crate::action_target::ActionTarget;
pub use crate::actions_column::{ActionsColumn, SlotRow};
pub use crate::actions_data::ActionsData;
pub use crate::amount::Amount;
pub use crate::attack_aim::AttackAim;
pub use crate::cast_spends::CastSpends;
pub use crate::channel_call::{ChannelCall, ChannelStep, CutChannels};
pub use crate::channel_pay::ChannelPay;
pub use crate::checked_action::CheckedAction;
pub use crate::cooldown_holder::CooldownHolder;
pub use crate::cooldowns::{CooldownSet, Cooldowns, SlotCommit, SlotSelect};
pub use crate::cost_target::CostTarget;
pub use crate::cut::Cut;
pub use crate::delivery::{Delivery, DeliveryAim, DeliveryAims};
pub use crate::delivery_section::{DeliverySection, DeliverySections};
pub use crate::effect_list_book::{EffectListBook, ListCall};
pub use crate::effect_names::EffectNames;
pub use crate::end_tethered_effect_data::EndTetheredEffectData;
pub use crate::error::{ActionError, ActionField, ActionProblem, SlotError, SlotKindsError};
pub use crate::fan::Fan;
pub use crate::first_effect_data::{FirstCaseData, FirstEffectData};
pub use crate::in_progress::{InProgress, OrderPhase};
pub use crate::kind_section::{KindSection, KindSections};
pub use crate::kind_takes::{KindTakes, Takes};
pub use crate::launch_id::LaunchId;
pub use crate::list_hook::{ListHook, OnChannelTick, OnEnd, OnHit, OnResolve};
pub use crate::listed_effect::applied_list::AppliedList;
pub use crate::listed_effect::effect_data::{EffectData, LaunchLists};
pub use crate::listed_effect::effect_spec::EffectSpec;
pub use crate::listed_effect::error::{EffectError, EffectRule};
pub use crate::listed_effect::listed_spec::{EffectTo, ListedAt, ListedSpec};
pub use crate::listed_effect::{EffectResolveCx, EffectRuleCx, ListedEffect, ListedEffects};
pub use crate::lists_of::{ListsOf, ReachHook};
pub use crate::loaded_action::LoadedAction;
pub use crate::loadout_ranks::LoadoutRanks;
pub use crate::mode_reach_data::{ModeReachData, ModeReachPatch};
pub use crate::nearest_effect_data::NearestEffectData;
pub use crate::needed_level::NeededLevel;
pub use crate::payer::Payer;
pub use crate::pipeline_field::PipelineField;
pub use crate::planned_effect::PlannedEffect;
pub use crate::player_bars::{
    BarChange, BarredOrder, MakingBar, PlayerBars, TypeBar, TypeBarredData, UnitCommand,
};
pub use crate::player_cooldowns::PlayerCooldowns;
pub use crate::price::Price;
pub use crate::public_timers::{PublicTimer, PublicTimers};
pub use crate::purse::Purse;
pub use crate::range_bonus::{RangeBonus, Stretch};
pub use crate::range_field::RangeField;
pub use crate::range_fit::RangeFit;
pub use crate::rank_toggle::{DrainRate, PoolDrain, RankToggle, ToggleDrain};
pub use crate::rank_values::{ChannelRule, ChargeRule, LoadedRanks, RankValues};
pub use crate::reach_book::ReachBook;
pub use crate::reach_from::ReachFrom;
pub use crate::reached::Reached;
pub use crate::remove_effect_data::RemoveEffectData;
pub use crate::replace_effect_data::ReplaceEffectData;
pub use crate::shot_damage::ShotDamage;
pub use crate::shots::{Shot, ShotLaunch, Shots};
pub use crate::slot_aim::SlotAim;
pub use crate::slot_claims::{SlotClaim, SlotClaims};
pub use crate::slot_kind::SlotKind;
pub use crate::slot_kind_book::SlotKindBook;
pub use crate::slot_kind_data::{SlotKindData, SlotRanks};
pub use crate::slot_kinds::SlotKinds;
pub use crate::spawn_effect_data::{SpawnBorder, SpawnClearData, SpawnEffectData, SpawnInsideData};
pub use crate::spawn_level::SpawnLevel;
pub use crate::spawn_scatter::SpawnScatter;
pub use crate::targeting::Targeting;
pub use crate::targets::{AimedTarget, Targets};
pub use crate::tethered_end::TetheredEnd;
pub use crate::turret_mount::TurretMount;
pub use crate::type_slots_data::TypeSlotsData;
pub use crate::unslotted_cast::UnslottedCast;

/// The core's actions: every action a match loads, and the slots units hold them in.
#[derive(Debug)]
pub struct Actions;

/// The steps of the action pipeline, in each stage in the order listed, which each capability
/// that acts puts its own sets at: the steps' order is the order of every capability's part of
/// an action (02-engine-core.md, Sets order against the steps of the modules they build on).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash, EnumAll)]
pub enum ActionsSystems {
    /// After the tick begins: toggled actions pay for the tick.
    Toggle,
    /// The tick's commands learn ranks.
    Learn,
    /// The tick's commands queue and cancel what units make.
    Queue,
    /// The tick's commands buy, sell and swap what units carry.
    Trade,
    /// The tick's commands order units.
    Order,
    /// Once the tick's orders and expiries are in: the actions' charges hold, before the
    /// grants of the passives that wait for a ready action.
    HoldAtInputs,
    /// Units chase their targets.
    Chase,
    /// Attacks wind up.
    WindUp,
    /// After attacks start: what each unit was ordered starts, each kind's orders by the
    /// capability that runs the kind.
    Start,
    /// The deliveries in flight travel.
    Travel,
    /// The tick's hits land.
    Hit,
    /// The deliveries due trigger.
    Trigger,
    /// Once the deliveries flew and triggered: their hits and ends run their actions' hooks.
    Deliver,
    /// The actions going off pay their toggles.
    Pay,
    /// The attacks going off strike, once the grants of the strike apply.
    Strike,
    /// Once the attacks going off struck: the tick's shots become launches.
    Fire,
    /// The due casts resolve.
    Cast,
    /// Once the due casts resolved: the tick's launches take off.
    Launch,
    /// The tick's areas land, before the modifiers' intervals come.
    Land,
    /// Once the tick's damage is dealt and before units die: what the damage launched lands,
    /// and the sources push what the tick spent.
    Resolve,
}

impl ModuleSystems for ActionsSystems {
    const ALL: &'static [Self] = &Self::ALL;

    fn place(self) -> SetPlace {
        let stage = SetPlace::stage;
        match self {
            Self::Toggle => stage(SimSystems::Inputs).after(UnitsSystems::Begin),
            Self::Learn => stage(SimSystems::Inputs).after(Self::Toggle),
            Self::Queue => stage(SimSystems::Inputs).after(Self::Learn),
            Self::Trade => stage(SimSystems::Inputs).after(Self::Queue),
            Self::Order => stage(SimSystems::Inputs).after(Self::Trade),
            Self::HoldAtInputs => stage(SimSystems::Inputs).after(Self::Order),
            Self::Chase => stage(SimSystems::Act),
            Self::WindUp => stage(SimSystems::Act).after(Self::Chase),
            Self::Start => stage(SimSystems::Act).after(Self::WindUp),
            Self::Travel => stage(SimSystems::Hit),
            Self::Hit => stage(SimSystems::Hit).after(Self::Travel),
            Self::Trigger => stage(SimSystems::Hit).after(Self::Hit),
            Self::Deliver => stage(SimSystems::Hit).after(Self::Trigger),
            Self::Pay => stage(SimSystems::Hit).after(Self::Deliver),
            Self::Strike => stage(SimSystems::Hit).after(Self::Pay),
            Self::Fire => stage(SimSystems::Hit).after(Self::Strike),
            Self::Cast => stage(SimSystems::Hit).after(Self::Fire),
            Self::Launch => stage(SimSystems::Hit).after(Self::Cast),
            Self::Land => stage(SimSystems::Hit).after(Self::Launch),
            // After the timed deaths, which a kill of the tethered this tick asks for.
            Self::Resolve => stage(SimSystems::Resolve).after(UnitsSystems::Expire),
        }
    }
}

impl Module for Actions {
    const CAPABILITY: Option<Capability> = None;
    const NEEDS: &'static [Capability] = &[];
    const USES: &'static [Capability] = &[];
    type Systems = ActionsSystems;

    fn declare<D: Declarations>(d: &mut D) {
        d.section::<ActionsData>();
        d.section::<TypeSlotsData>();
        d.section::<SlotKinds>();
        d.section::<ModeReachData>();
        d.book::<ReachBook>(ReachBook::build);
        d.component::<ActionSlots>();
        d.component::<ActionProgress>();
        d.component::<SlotTimes>();
        d.component::<PlayerCooldowns>();
        d.part::<Player, PlayerCooldowns>(|at| {
            let book = at.world().get_resource::<ActionBook>()?;
            PlayerCooldowns::any(book).then(PlayerCooldowns::default)
        });
        d.section::<TypeBarredData>();
        d.book::<StartBarBook>(StartBarBook::build);
        d.component::<PlayerBars>();
        d.part::<Player, PlayerBars>(|at| at.world().get_resource::<StartBarBook>()?.at_start());
        d.component::<PublicTimers>();
        d.removals::<Owner>();
        d.removals::<Unfinished>();
        d.removals::<Dead>();
        d.removals::<SlotTimes>();
        d.part::<Player, PublicTimers>(|at| {
            let book = at.world().get_resource::<ActionBook>()?;
            PublicTimers::any(book).then(PublicTimers::default)
        });
        d.timed::<Charges>();
        d.timed::<Resolves>();
        d.timed::<ChannelSteps>();
        d.timed::<AttackTargets>();
        d.timed::<OrderSteps>();
        d.observer(OrderSteps::forget_gone);
        d.scratch::<Shots>();
        d.require::<ActionSlots, SlotTimes>();
        d.require::<ActionSlots, ActionProgress>();
        d.names::<ActionId>(ActionLoad::names);
        d.extend::<NameChecks>(CostTarget::name_check);
        d.fact::<ActionLoad>(ActionLoad::build);
        d.book::<ActionBook>(ActionLoad::book);
        d.book::<EffectListBook>(ActionLoad::effects);
        d.book::<SlotKindBook>(SlotKindBook::build);
        d.names::<SlotKind>(SlotKindBook::name_table);
        d.listed::<SpawnEffectData>();
        d.listed::<RemoveEffectData>();
        d.listed::<ReplaceEffectData>();
        d.listed::<EndTetheredEffectData>();
        d.listed::<FirstEffectData>();
        d.listed::<NearestEffectData>();
        d.column::<ActionsColumn, RowReads>(ActionsColumn::fill_row);
        d.api(ActionsApi::register);
        d.book::<ById<UnitType, ActionSlots>>(ActionSlots::book);
        d.fact::<SlotClaims>(|_| Ok(SlotClaims::default()));
        d.fact::<DeliveryAims>(|_| Ok(DeliveryAims::default()));
        d.rule(SlotClaims::rule);
        d.rule(Self::rule);
        d.fact::<ActionRanks>(ActionRanks::build);
        d.rule(ActionRanks::rule);
        d.extend::<NamedScripts>(Self::named_scripts);
        d.extend::<NamedTexts>(Self::named_texts);
        d.part::<BodyUnit, ActionSlots>(|at| at.of_type::<ActionSlots>().cloned());
        d.part::<BodyUnit, SlotTimes>(|at| {
            let slots = at.of_type::<ActionSlots>()?;
            let world = at.world();
            let now = world.resource::<SimTick>().start();
            Some(SlotTimes::spawned(
                slots,
                world.resource::<ActionBook>(),
                now,
            ))
        });
        d.part::<BodyUnit, ActionProgress>(|at| {
            at.of_type::<ActionSlots>()
                .map(|_| ActionProgress::default())
        });
    }

    /// Adds the actions to a match whose core is installed, with none loaded yet, and the holds
    /// of every action's charges as each tick starts, which a cast of any match draws. The start
    /// of an action is the abilities'.
    fn install(cx: &mut InstallCx<'_, Self::Systems>) {
        cx.add(ActionsSystems::HoldAtInputs, Holds::hold_charges);
        cx.add(
            ActionsSystems::HoldAtInputs,
            Holds::hold_waits.after(Holds::hold_charges),
        );
        // A client holds only the units it sees, so the server alone lists their timers.
        cx.server(
            ActionsSystems::HoldAtInputs,
            PublicTimers::list
                .after(Holds::hold_waits)
                .run_if(any_with_component::<PublicTimers>),
        );
    }
}

#[cfg(feature = "internals")]
pub mod internals {
    pub use crate::action_slots::action_progress::progress_dues::internals::LooseDues;

    use std::sync::Arc;

    use bevy_ecs::world::World;
    use campfire_common::Ticks;
    use campfire_declarations::internals::BookLoad;
    use campfire_math::{Distance, Num};
    use campfire_names::MatchNames;
    use campfire_players::ResourceAmount;
    use campfire_script::HookSet;
    use campfire_sim::Capability;
    use campfire_units::PoolCost;
    use campfire_values::{ActionId, PackageIndex, UnitType};

    use crate::Actions;
    use crate::action::{Action, Aim};
    use crate::action_book::ActionBook;
    use crate::action_cooldown::{ActionCooldown, SlotCooling};
    use crate::action_data::ActionData;
    use crate::action_kind::ActionKind;
    use crate::action_range::ActionRange;
    use crate::delivery::{Delivery, DeliveryAim};
    use crate::effect_list_book::EffectListBook;
    use crate::effect_names::EffectNames;
    use crate::fan::Fan;
    use crate::rank_toggle::RankToggle;
    use crate::rank_values::{CostRun, RankValues};

    impl Actions {
        /// The action `name` of `package`, as the match loaded it.
        pub fn named(world: &World, package: PackageIndex, name: &str) -> Option<ActionId> {
            world
                .resource::<ActionBook>()
                .names()
                .named((package, name))
        }

        /// Adds `action`, named `name` in its package, of no script, passive or hold, of one
        /// rank of no cooldown, charges, toggle, channel or charge, to the match's action book.
        pub fn add(world: &mut World, name: &str, action: TestAction) -> ActionId {
            let resource_costs: Box<[ResourceAmount]> = action.resource_cost.into_iter().collect();
            Self::push(
                world,
                name,
                Action {
                    package: PackageIndex::MODE,
                    kind: action.kind,
                    passive: None,
                    hold: None,
                    when: None,
                    aim: action.aim,
                    ranks: vec![RankValues {
                        range: action.range,
                        min_range: action.min_range,
                        clear_line: action.clear_line,
                        cooldown: action.cooldown,
                        cost: action.cost,
                        windup: action.windup,
                        charges: None,
                        toggle: None,
                        channel: None,
                        charge: None,
                        resource_cost: CostRun::whole(&resource_costs),
                    }],
                    resource_costs,
                    script: None,
                    hooks: HookSet::default(),
                    delivery: action.delivery,
                    pays: None,
                    cooldown: ActionCooldown::Unit(action.cooling),
                },
            )
        }

        /// Adds a toggle that pays `cost` as each attack of its caster goes off, at no other
        /// cost, to the match's action book.
        pub fn add_attack_toggle(world: &mut World, cost: PoolCost) -> ActionId {
            Self::push(
                world,
                "toggle",
                Action {
                    package: PackageIndex::MODE,
                    kind: ActionKind::Cast,
                    passive: None,
                    hold: None,
                    when: None,
                    aim: Aim::None,
                    ranks: vec![RankValues {
                        range: ActionRange::meters(Num::ZERO),
                        min_range: None,
                        clear_line: None,
                        cooldown: Ticks::ZERO,
                        cost: PoolCost::default(),
                        windup: Ticks::ZERO,
                        charges: None,
                        toggle: Some(RankToggle::Attack(cost)),
                        channel: None,
                        charge: None,
                        resource_cost: CostRun::EMPTY,
                    }],
                    resource_costs: Box::default(),
                    script: None,
                    hooks: HookSet::default(),
                    delivery: None,
                    pays: None,
                    cooldown: ActionCooldown::Unit(SlotCooling::default()),
                },
            )
        }

        /// Adds a rank to the action `id` of the match's book: its last one's values, winding up
        /// `windup`.
        pub fn add_rank(world: &mut World, id: ActionId, windup: Ticks) {
            ActionBook::amend(world, |_, book| book.add_rank(id, windup));
        }

        /// Adds `action`, named `name` in its package, to the match's action book, and its name
        /// to the match's names.
        pub fn push(world: &mut World, name: &str, action: Action) -> ActionId {
            let id = ActionBook::amend(world, |_, book| book.push(name, action));
            ActionBook::share_table(world, |book| Arc::clone(book.names()));
            id
        }
    }

    /// An action tests add: its kind, its aim, its range, its minimum, its clear line and its
    /// windup at its one rank, its cost
    /// in pools and in a player resource, its delivery, and its cooldown and how it cools.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TestAction {
        pub kind: ActionKind,
        pub aim: Aim,
        pub range: ActionRange,
        pub min_range: Option<Distance>,
        pub clear_line: Option<Distance>,
        pub windup: Ticks,
        pub cost: PoolCost,
        pub resource_cost: Option<ResourceAmount>,
        pub delivery: Option<Delivery>,
        pub cooldown: Ticks,
        pub cooling: SlotCooling,
    }

    impl TestAction {
        /// An action of `kind` at `aim` within `range` that winds up `windup`, costing nothing
        /// and delivering at once.
        pub fn new(kind: ActionKind, aim: Aim, range: ActionRange, windup: Ticks) -> Self {
            Self {
                kind,
                aim,
                range,
                min_range: None,
                clear_line: None,
                windup,
                cost: PoolCost::default(),
                resource_cost: None,
                delivery: None,
                cooldown: Ticks::ZERO,
                cooling: SlotCooling::default(),
            }
        }

        /// The same action, delivering a homing projectile of `unit_type`.
        #[must_use]
        pub fn homing(self, unit_type: UnitType) -> Self {
            Self {
                delivery: Some(Delivery {
                    unit_type,
                    capability: Capability::Projectiles,
                    fan: Fan::ONE,
                    aim: DeliveryAim::AtUnit,
                }),
                ..self
            }
        }
    }

    impl Actions {
        /// Loads the effect lists of `action` of `package`, which loaded last from `data`, which
        /// the package load checked: each name resolved to its id by the match's names, each
        /// param to its place among the action's params.
        pub fn load_effect_lists(
            world: &mut World,
            action: ActionId,
            package: PackageIndex,
            data: &ActionData,
        ) {
            let book = world.remove_resource::<EffectListBook>();
            let book = book.expect("a match of actions holds its effect lists");
            let match_names = world.resource::<MatchNames>();
            let (tables, tags) = (match_names.tables(), match_names.tags());
            let names = EffectNames::new(tables, tags, &data.keys.params, package);
            let lists = book.pushed(action, data, names);
            world.insert_resource(lists.expect("a test's effect lists name what its match has"));
        }
    }
}
