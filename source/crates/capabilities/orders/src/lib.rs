// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]
#![expect(
    clippy::type_complexity,
    reason = "a Bevy query names its data and its filters in one type"
)]

use bevy_ecs::schedule::{IntoScheduleConfigs, ScheduleConfigs, SystemSet};
use bevy_ecs::system::ScheduleSystem;
use campfire_actions::{ActionSlots, ActionsSystems};
use campfire_common::EnumAll;
use campfire_declarations::{
    ById, ClientForm, Declarations, InstallCx, Module, ModuleSystems, NamedScripts, ServerForm,
    SetPlace,
};
use campfire_navigation::NavigationSystems;
use campfire_players::DroppedOrders;
use campfire_script::{ApiVersion, Status};
use campfire_sim::{Capability, SimSystems};
use campfire_stats::{ModifierAppliers, StatsSystems};
use campfire_units::{BodyUnit, Due, MoveStep, UnitGrid};
use campfire_values::UnitType;
use campfire_vision::TeamSight;

use crate::ai::OnThink;
use crate::beacon_book::BeaconBook;
use crate::beacons::BeaconQueue;
use crate::thinking::ThinkDue;
use crate::wandering::Wandering;

mod acquire;
mod acquire_data;
mod acquiring;
mod ai;
mod ai_data;
mod attack_move;
mod beacon_book;
mod beacons;
mod destinations;
mod error;
mod formation;
mod group_offset_book;
mod guard;
mod guard_book;
mod guarding;
mod hunt;
mod hunt_book;
mod hunting;
mod mode_beacon_data;
mod mode_group_offset_data;
mod mode_guard_data;
mod mode_hunt_data;
mod mode_priority_data;
mod mode_retaliation_data;
mod mode_scatter_data;
mod mode_stances_data;
mod mode_wander_data;
mod next_turn;
mod order_drop_cause;
mod order_group;
mod orders_api;
mod orders_directive;
mod orders_effect;
mod priority_book;
mod priority_effect;
mod priority_set_id;
mod priority_sets;
mod ranking;
mod resetting;
mod retaliate;
mod retaliate_data;
mod retaliating;
mod retaliation_book;
mod scatter_book;
mod stance_book;
mod stance_data;
mod stance_effect;
mod stance_id;
mod sweep_effect_data;
mod target_priorities;
mod thinking;
mod unit_order;
mod unit_orders;
mod unit_stance;
mod wander_about;
mod wander_book;
mod wander_data;
mod wander_range;
mod wandering;
mod wanders;
mod waypoints;
mod withdraw_effect_data;

pub use crate::acquire::{Acquire, NextScan};
pub use crate::acquire_data::{AcquireData, AcquirePatch};
pub use crate::acquiring::Acquiring;
pub use crate::ai::{Ai, NextThink};
pub use crate::ai_data::AiData;
pub use crate::attack_move::AttackMove;
pub use crate::beacons::Beacons;
pub use crate::destinations::Destinations;
pub use crate::error::{
    AcquireError, AiError, GuardError, InvertedRange, OrdersRefusal, RetaliationError, WanderError,
    WithdrawError,
};
pub use crate::formation::{Formation, FormationKey, FormationPlace};
pub use crate::group_offset_book::GroupOffsetBook;
pub use crate::guard::{Guard, GuardPhase, GuardPost, GuardSpan, GuardSweep, GuardTargets};
pub use crate::guard_book::GuardBook;
pub use crate::guarding::Guarding;
pub use crate::hunt::{Hunt, Seeking};
pub use crate::hunt_book::HuntBook;
pub use crate::hunting::Hunting;
pub use crate::mode_beacon_data::{ModeBeaconData, ModeBeaconPatch};
pub use crate::mode_group_offset_data::{ModeGroupOffsetData, ModeGroupOffsetPatch};
pub use crate::mode_guard_data::{ModeGuardData, ModeGuardPatch};
pub use crate::mode_hunt_data::{ModeHuntData, ModeHuntPatch};
pub use crate::mode_priority_data::{ModePriorityData, ModePriorityPatch};
pub use crate::mode_retaliation_data::{ModeRetaliationData, ModeRetaliationPatch};
pub use crate::mode_scatter_data::{ModeScatterData, ModeScatterPatch};
pub use crate::mode_stances_data::ModeStancesData;
pub use crate::mode_wander_data::{ModeWanderData, ModeWanderPatch};
pub use crate::next_turn::{NextTurn, TurnSpec};
pub use crate::order_drop_cause::OrderDropCause;
pub use crate::orders_api::OrdersApi;
pub use crate::orders_directive::OrdersDirective;
pub use crate::priority_book::PriorityBook;
pub use crate::priority_set_id::PrioritySetId;
pub use crate::priority_sets::{PrioritySet, PrioritySets};
pub use crate::resetting::Resetting;
pub use crate::retaliate::Retaliate;
pub use crate::retaliate_data::{RetaliateData, RetaliatePatch};
pub use crate::retaliating::Retaliating;
pub use crate::retaliation_book::RetaliationBook;
pub use crate::scatter_book::ScatterBook;
pub use crate::stance_book::StanceBook;
pub use crate::stance_data::{StanceData, StanceMoves};
pub use crate::stance_id::StanceId;
pub use crate::sweep_effect_data::SweepEffectData;
pub use crate::target_priorities::TargetPriorities;
pub use crate::thinking::Thinking;
pub use crate::unit_order::{HeldOrder, UnitOrder};
pub use crate::unit_orders::{OrderQueue, UnitOrders};
pub use crate::unit_stance::UnitStance;
pub use crate::wander_about::WanderAbout;
pub use crate::wander_book::WanderBook;
pub use crate::wander_data::WanderData;
pub use crate::wander_range::WanderRange;
pub use crate::wanders::Wanders;
pub use crate::waypoints::Waypoints;
pub use crate::withdraw_effect_data::WithdrawEffectData;

/// The steps of `orders`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash, EnumAll)]
pub enum OrdersSystems {
    /// The tick's commands become each unit's current order.
    Commands,
    /// Units chase their targets, after path walkers walk, before attacks start.
    Chase,
    /// The idle units due this tick scan for a target, before AI thinks.
    Scan,
    /// AI of the units due this tick issues orders.
    Think,
    /// Once the tick's damage is dealt and its units died, in Resolve: the damaged units call their
    /// allies to retaliate.
    Retaliate,
}

impl ModuleSystems for OrdersSystems {
    const ALL: &'static [Self] = &Self::ALL;

    fn place(self) -> SetPlace {
        match self {
            Self::Commands => SetPlace::at(ActionsSystems::Order),
            Self::Chase => {
                SetPlace::at(ActionsSystems::Chase).after(NavigationSystems::FollowPaths)
            }
            Self::Scan => SetPlace::stage(SimSystems::Think).before(Self::Think),
            Self::Think => SetPlace::stage(SimSystems::Think),
            Self::Retaliate => SetPlace::stage(SimSystems::Resolve).after(StatsSystems::Hold),
        }
    }
}

/// The `orders` capability: units that take orders from a player, or from the AI script of their
/// type.
#[derive(Debug)]
pub struct Orders;

impl Module for Orders {
    const CAPABILITY: Option<Capability> = Some(Capability::Orders);
    const NEEDS: &'static [Capability] = &[Capability::Navigation, Capability::Stats];
    const USES: &'static [Capability] = &[Capability::Vision];
    type Systems = OrdersSystems;

    fn declare<D: Declarations>(d: &mut D) {
        d.section::<AiData>();
        d.section::<AcquireData>();
        d.component::<NextScan>();
        d.timed::<NextScan>();
        d.observer(NextScan::revived);
        d.part::<BodyUnit, NextScan>(|at| at.of_type::<Acquire>().map(|_| NextScan::FIRST));
        d.component::<AttackMove>();
        d.timed::<AttackMove>();
        d.part::<BodyUnit, AttackMove>(|at| at.of_type::<Acquire>().map(|_| AttackMove::None));
        d.section::<ModeGuardData>();
        d.book::<GuardBook>(GuardBook::build);
        d.component::<Guard>();
        d.timed::<Guard>();
        d.part::<BodyUnit, Guard>(|at| at.of_type::<Acquire>().map(|_| Guard::NONE));
        d.section::<ModeHuntData>();
        d.book::<HuntBook>(HuntBook::build);
        d.component::<Hunt>();
        d.timed::<Hunt>();
        d.part::<BodyUnit, Hunt>(|at| at.of_type::<Acquire>().map(|_| Hunt::NONE));
        d.book::<ById<UnitType, Acquire>>(Acquire::book);
        d.section::<ModePriorityData>();
        d.book::<PriorityBook>(PriorityBook::build);
        d.resource::<PrioritySets>();
        d.component::<TargetPriorities>();
        d.listed::<SweepEffectData>();
        d.listed::<WithdrawEffectData>();
        d.section::<ModeRetaliationData>();
        d.section::<RetaliateData>();
        d.book::<RetaliationBook>(RetaliationBook::build);
        d.book::<ById<UnitType, Retaliate>>(Retaliate::book);
        d.component::<NextThink>();
        d.timed::<NextThink>();
        d.observer(NextThink::revived);
        d.part::<BodyUnit, NextThink>(|at| at.of_type::<Ai>().map(|_| NextThink::FIRST));
        d.section::<WanderData>();
        d.book::<ById<UnitType, WanderData>>(WanderData::book);
        d.component::<Wanders>();
        d.part::<BodyUnit, Wanders>(|at| at.of_type::<WanderData>().map(|_| Wanders));
        d.section::<ModeWanderData>();
        d.book::<WanderBook>(WanderBook::build);
        d.component::<WanderAbout>();
        d.state::<BodyUnit, WanderAbout>();
        d.section::<ModeStancesData>();
        d.book::<StanceBook>(StanceBook::build);
        d.names::<StanceId>(StanceBook::name_table);
        d.component::<UnitStance>();
        d.section::<ModeScatterData>();
        d.book::<ScatterBook>(ScatterBook::build);
        d.section::<ModeGroupOffsetData>();
        d.book::<GroupOffsetBook>(GroupOffsetBook::build);
        d.section::<ModeBeaconData>();
        d.book::<BeaconBook>(BeaconBook::build);
        d.engine_tags(&[Beacons::TAG]);
        d.component::<Waypoints>();
        d.timed::<Waypoints>();
        d.require::<MoveStep, Waypoints>();
        d.part::<BodyUnit, Waypoints>(|at| at.of_type::<MoveStep>().map(|_| Waypoints::NONE));
        d.component::<Formation>();
        d.require::<MoveStep, Formation>();
        d.part::<BodyUnit, Formation>(|at| at.of_type::<MoveStep>().map(|_| Formation::NONE));
        d.component::<HeldOrder>();
        d.timed::<HeldOrder>();
        d.require::<ActionSlots, HeldOrder>();
        d.part_with::<ActionSlots, HeldOrder>();
        d.component::<Resetting>();
        d.state::<BodyUnit, Resetting>();
        d.scratch::<OrderQueue>();
        d.scratch::<BeaconQueue>();
        d.report::<DroppedOrders<OrderDropCause>>();
        d.scratch::<Due<ThinkDue>>();
        d.book::<ById<UnitType, Ai>>(Ai::book);
        d.rule(Ai::avatar_rule);
        d.extend::<ModifierAppliers>(Ai::applied_ways);
        d.extend::<NamedScripts>(Ai::named_scripts);
        d.api(OrdersApi::register);
        d.hook::<OnThink>(Status::Runs(ApiVersion::FIRST));
    }

    /// Adds orders to a match: in Inputs, after the orders of the capabilities before it, the
    /// units on a move that stand walk on along their paths, the tick's orders are checked and
    /// become current, and, on a server of a mode of `[beacons]`, the beacons they place and
    /// remove come and go; in Think, the units that attack-move and stand walk on, then, on a
    /// match that computes the state, the guards due watch, and the idle units due scan for a
    /// target, then the resets whose units arrived end, and the units due this tick think; in
    /// Resolve, once its dead died, on a server of a mode of `[retaliation]`, the units the tick's
    /// damage struck call their allies; in Act, before combat starts attacks, after path walkers
    /// walk, units chase their targets. It builds on the core `Units` installs, on navigation and
    /// on stats. Without the core's scripts, as on a client, no unit thinks. An order's targets are
    /// checked as the server's vision sees them, or, on a predicting client, as the units it holds.
    fn install(cx: &mut InstallCx<'_, Self::Systems>) {
        cx.by_role(
            OrdersSystems::Commands,
            Self::check_orders::<ServerForm>(),
            Self::check_orders::<ClientForm>(),
        );
        cx.by_role(
            OrdersSystems::Chase,
            Destinations::chase::<ServerForm>,
            Destinations::chase::<ClientForm>,
        );
        // A predicting client walks its own units' attack-moves on as the server does, as it
        // predicts them (10-replication-audiences.md, A client writes only what it predicts or
        // derives).
        cx.add(OrdersSystems::Scan, AttackMove::walk_on);
        cx.server(
            OrdersSystems::Scan,
            (
                UnitGrid::before_reading(Guarding::watch),
                UnitGrid::before_reading(Hunting::seek),
                UnitGrid::before_reading(Acquiring::scan),
            )
                .chain()
                .after(AttackMove::walk_on),
        );
        let wanders = cx
            .book::<ById<UnitType, WanderData>>()
            .is_some_and(|book| !book.is_empty())
            || cx.book::<WanderBook>().is_some_and(|book| book.0.is_some());
        if wanders {
            cx.server(
                OrdersSystems::Scan,
                Wandering::wander.after(Acquiring::scan),
            );
        }
        let beacons = cx
            .book::<BeaconBook>()
            .is_some_and(|beacon| beacon.0.is_some());
        if beacons {
            cx.server(
                OrdersSystems::Commands,
                Beacons::apply.after(UnitOrders::apply_player_orders),
            );
        }
        let retaliates = cx
            .book::<RetaliationBook>()
            .is_some_and(|retaliation| retaliation.0.is_some());
        if retaliates {
            cx.server(
                OrdersSystems::Retaliate,
                UnitGrid::before_reading(Retaliating::call),
            );
        }
        cx.scripted(
            OrdersSystems::Think,
            (
                Thinking::end_dead_resets,
                Thinking::collect_thinkers,
                Thinking::think,
            )
                .chain(),
        );
    }
}

impl Orders {
    /// The systems that walk the units on a move on along their paths, as a predicting client
    /// runs them too, so it predicts each path's end, then check the tick's orders, each order's
    /// targets as `S` sees them, and apply them.
    fn check_orders<S: TeamSight>() -> ScheduleConfigs<ScheduleSystem> {
        (
            Waypoints::walk_on,
            UnitOrders::release_held,
            UnitOrders::check_player_orders::<S>,
            UnitOrders::apply_player_orders,
        )
            .chain()
    }
}

#[cfg(feature = "internals")]
pub mod internals {
    use std::mem;
    use std::num::NonZeroU8;
    use std::sync::Arc;

    use bevy_ecs::world::World;
    use campfire_actions::{ActionProgress, InProgress, SlotTimes};
    use campfire_common::Tick;
    use campfire_declarations::ById;
    use campfire_declarations::internals::BookLoad;
    use campfire_math::{Distance, Num};
    use campfire_names::{Filter, Filters, MatchNames};
    use campfire_script::ScriptId;
    use campfire_sim::internals::SimWorldInternals;
    use campfire_sim::{MatchRate, StableId};
    use campfire_units::{ScriptBook, UnitTypeCore, Units};
    use campfire_values::{
        FilterData, PackageIndex, PackagePath, Scalar, ScriptSource, TagFilterData, UnitType,
    };

    use crate::Orders;
    use crate::acquire::Acquire;
    use crate::ai::{Ai, ThinkScript};
    use crate::ai_data::AiData;
    use crate::beacon_book::{BeaconBook, BeaconRule};
    use crate::error::AiError;
    use crate::group_offset_book::GroupOffsetBook;
    use crate::guard_book::{GuardBook, GuardRule};
    use crate::hunt_book::HuntBook;
    use crate::mode_stances_data::ModeStancesData;
    use crate::priority_book::PriorityBook;
    use crate::priority_set_id::PrioritySetId;
    use crate::priority_sets::PrioritySets;
    use crate::retaliate::Retaliate;
    use crate::retaliation_book::{RetaliationBook, RetaliationRule};
    use crate::scatter_book::ScatterBook;
    use crate::stance_book::StanceBook;
    use crate::wander_book::WanderBook;
    use crate::wander_data::WanderData;

    impl Orders {
        /// Gives the match the mode's `[stances]` of `stances`, and their names.
        pub fn load_stances(world: &mut World, stances: &ModeStancesData) {
            let book = StanceBook::of(stances).unwrap();
            let names = Arc::clone(book.names());
            world.insert_resource(book);
            MatchNames::amend(world, |_, match_names| match_names.set_table(names));
        }

        /// Gives `unit_type`, of the mode's package, its AI, with its compiled script: the think
        /// period in milliseconds becomes whole ticks at the match's rate, rounded up, and at
        /// least one.
        pub fn load_ai(
            world: &mut World,
            unit_type: UnitType,
            data: &AiData,
            script: ScriptId,
        ) -> Result<(), AiError> {
            let rate = *world.resource::<MatchRate>();
            let script = ThinkScript {
                id: script,
                by: PackageIndex::MODE,
            };
            let ai = Ai::of(data, script, world.resource::<ScriptBook>(), rate)?;
            ById::<UnitType, Ai>::amend(world, |_, book| book.set(unit_type, ai));
            Ok(())
        }
    }

    impl Orders {
        /// Sets the priority of each type of `types` in the set `set`, and its default to
        /// `default`, as the mode's `set_target_priority` and `set_default_target_priority` would.
        pub fn load_priorities(
            world: &mut World,
            set: PrioritySetId,
            default: i64,
            types: &[(UnitType, i64)],
        ) {
            let mut sets = world.resource_mut::<PrioritySets>();
            sets.set_default(set, default);
            for &(unit_type, priority) in types {
                sets.set_type(set, unit_type, priority);
            }
        }

        /// Sets the distance that takes a point off a target's priority, as the mode's
        /// `[target_priority] step` would.
        pub fn load_priority_step(world: &mut World, step: Num) {
            world.insert_resource(PriorityBook(Some(step)));
        }

        /// Gives `unit_type` its idle scan, as its `acquire` section would: each `scan_ms`, at
        /// the match's rate, of the units any of `targets` selects.
        pub fn load_acquire(
            world: &mut World,
            unit_type: UnitType,
            scan_ms: u64,
            targets: &[&str],
        ) {
            let rate = *world.resource::<MatchRate>();
            let targets: Vec<FilterData> = targets
                .iter()
                .map(|text| FilterData::parse(text).expect("a test's filter"))
                .collect();
            let tags = world.resource::<MatchNames>().tags();
            let every = TagFilterData::default();
            let acquire = Acquire {
                period: rate.duration(scan_ms).expect("a test's period"),
                targets: Filters::resolve(&targets, tags).expect("a test's tags"),
                requires: Filter::resolve(every.filter(), tags).expect("a test's tags"),
            };
            ById::<UnitType, Acquire>::amend(world, |_, book| book.set(unit_type, acquire));
        }

        /// Makes the idle scan of `unit_type`, which `load_acquire` gave it, require of its unit's
        /// tags what the filter of `text` does, as its `acquire.requires` would.
        pub fn require_to_scan(world: &mut World, unit_type: UnitType, text: &str) {
            let filter = FilterData::parse(text).expect("a test's filter");
            let requires = Filter::resolve(&filter, world.resource::<MatchNames>().tags());
            let requires = requires.expect("a test's tags");
            ById::<UnitType, Acquire>::amend(world, |_, book| {
                let mut built = mem::take(book).reopen();
                let mut acquire = built.take(unit_type).expect("a scan of the type");
                acquire.requires = requires;
                built.set(unit_type, acquire);
                *book = built.build();
            });
        }

        /// Gives the match the mode's `[retaliation]`: the aggressors `aggressors` selects, within
        /// `distance` meters, its allies within `radius` meters answering for `chase_ms`.
        pub fn load_retaliation(
            world: &mut World,
            aggressors: &str,
            [distance, radius]: [i64; 2],
            chase_ms: u64,
        ) {
            let rate = *world.resource::<MatchRate>();
            let filter = FilterData::parse(aggressors).expect("a test's filter");
            let rule = RetaliationRule {
                aggressors: world
                    .resource::<MatchNames>()
                    .resolve_filter(&filter)
                    .expect("a test's tags"),
                distance: Self::meters(distance),
                radius: Self::meters(radius),
                chase: rate.duration(chase_ms).expect("a test's chase"),
            };
            RetaliationBook::amend(world, |_, book| book.0 = Some(rule));
        }

        /// Gives the match the mode's `[guard]`: ranges of `inner` and `outer` times its units'
        /// sight, a chase of `chase_ms`, and scans every `scan_ms` at the point and every
        /// `return_scan_ms` on the way back.
        pub fn load_guard(
            world: &mut World,
            [inner, outer]: [Num; 2],
            [chase_ms, scan_ms, return_scan_ms]: [u64; 3],
        ) {
            let rate = *world.resource::<MatchRate>();
            let time = |ms| rate.duration(ms).expect("a test's time");
            let rule = GuardRule {
                inner,
                outer,
                chase: time(chase_ms),
                scan: time(scan_ms),
                return_scan: time(return_scan_ms),
            };
            GuardBook::amend(world, |_, book| book.0 = Some(rule));
        }

        /// Gives the match the mode's `[hunt]`, seeking each `scan_ms`.
        pub fn load_hunt(world: &mut World, scan_ms: u64) {
            let rate = *world.resource::<MatchRate>();
            let scan = rate.duration(scan_ms).expect("a test's time");
            HuntBook::amend(world, |_, book| book.0 = Some(scan));
        }

        /// Gives the match the mode's `[wander]`, of `ranges`.
        pub fn load_wander(world: &mut World, ranges: WanderData) {
            WanderBook::amend(world, |_, book| book.0 = Some(ranges));
        }

        /// Gives the match the mode's `[group_offset]`, of `radii`.
        pub fn load_group_offset(world: &mut World, radii: u8) {
            GroupOffsetBook::amend(world, |_, book| book.0 = Some(radii));
        }

        /// Gives the match the mode's `[scatter]`, of `radii`.
        pub fn load_scatter(world: &mut World, radii: u8) {
            ScatterBook::amend(world, |_, book| book.0 = Some(radii));
        }

        /// Gives the match the mode's `[beacons]`: beacons of `unit`, `most` a player at once.
        pub fn load_beacons(world: &mut World, unit: UnitType, most: NonZeroU8) {
            BeaconBook::amend(world, |_, book| book.0 = Some(BeaconRule { unit, most }));
        }

        /// A test's length of `meters`, which is none below 0.
        const fn meters(meters: i64) -> Distance {
            Distance::new(Num::int(meters)).expect("a test's length")
        }

        /// Gives `unit_type` its `retaliate`, of `leash` and `reach` times its unit's watch.
        pub fn load_retaliate(world: &mut World, unit_type: UnitType, [leash, reach]: [Num; 2]) {
            assert!(leash >= Num::ZERO, "a test's ratio");
            assert!(reach >= Num::ZERO, "a test's ratio");
            let retaliate = Retaliate { leash, reach };
            ById::<UnitType, Retaliate>::amend(world, |_, book| book.set(unit_type, retaliate));
        }
    }

    impl Orders {
        /// A unit type of `tags` and `params`, and with the AI script `ai` when it has one,
        /// thinking every 250 ms.
        pub fn ai_type(
            world: &mut World,
            tags: &[&str],
            params: &[(&str, Scalar)],
            ai: Option<&str>,
        ) -> UnitType {
            let data = UnitTypeCore::of(tags, params);
            let unit_type = Units::load_next_type(world, &data);
            if let Some(source) = ai {
                let ai = AiData {
                    ai: ScriptSource::Own(PackagePath::parse("scripts/ai.rhai").unwrap()),
                    think_ms: 250,
                };
                let script = Units::compile_hooked(world, source).unwrap();
                Self::load_ai(world, unit_type, &ai, script).unwrap();
            }
            unit_type
        }

        /// When the attack it winds up strikes, if one winds up.
        pub fn strikes_at(world: &World, id: StableId) -> Option<Tick> {
            world
                .part::<ActionProgress>(id)
                .in_progress()
                .and_then(InProgress::resolves_at)
        }

        /// When its weapon may attack again.
        pub fn ready_at(world: &World, id: StableId) -> Tick {
            world.part::<SlotTimes>(id).slot(0).unwrap().ready_at
        }
    }
}
