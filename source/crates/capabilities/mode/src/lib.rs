//! The mode: its script, its state, its players' choices, and the units it spawns. It runs the
//! mode's hooks on the capabilities below it.

// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]

use std::sync::Arc;

use bevy_ecs::bundle::{Bundle, NoBundleEffect};
use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use bevy_ecs::world::World;
use campfire_actions::{ActionSlots, ActionsSystems};
use campfire_combat::{CombatSystems, Weigh, Weighers};
use campfire_common::{EnumAll, PlayerSlot};
use campfire_declarations::{
    BookAt, BookCx, BookError, BookPlace, ById, Declarations, InstallCx, Module, ModuleSystems,
    Section, SetPlace,
};
use campfire_names::MatchNames;
use campfire_navigation::{NavigationBook, OnPath, Walker, WalkerOnPath};
use campfire_players::{
    MatchEntity, Player, PlayerSlotHolder, Players, PlayersWorld, StartingPlayerSlot,
};
use campfire_production::{
    LimitBook, LimitData, ModeLimitsData, Production, ProductionSystems, TypeLimits,
};
use campfire_script::{
    ApiVersion, CallError, Ctx, Hook, HookSet, ModeEvents, PlannedCapability, ScriptRole,
    ScriptText, Status,
};
use campfire_sim::{Breach, Capability, IdAllocator, SimSystems, SimTick};
use campfire_units::{
    AudienceAll, AudienceNone, AudienceOwner, AudienceTeam, BodyForm, Dead, LeaveCallbacks, Life,
    MapBook, RegionBook, ScriptBook, SpawnAt, SpawnBatch, Spawner, UnitEntity, UnitsSystems,
};
use campfire_values::{Allegiance, Relations, Scalar, UnitType};
use campfire_vision::VisionSystems;

use crate::bounty_book::Bounty;
use crate::game_map::{GameMap, GameMapParts};
use crate::map_unit::MapUnit;
use crate::mode_api::ModeApi;
use crate::mode_call::ModeCall;
use crate::mode_hooks::{
    ModeHooks, OnGenerate, OnInput, OnMatchStart, OnPlayerJoin, OnPlayerLeave, OnQuestStage,
    OnSystem, OnTimer,
};
use crate::mode_script::ModeScript;
use crate::out_of_play_marks::OutOfPlayMarks;
use crate::placed_unit::PlacedPath;
use crate::save_asked::SaveAsked;
use crate::type_income::TypeIncome;
use crate::victory::Victory;

mod bounty_book;
mod bounty_data;
mod bounty_share;
mod bounty_share_effect_data;
mod call_timers;
mod calls;
mod camera_table;
mod caption_id;
mod choice_data;
mod choice_id;
mod choice_specs;
mod choices;
mod error;
mod game_map;
mod host_picks;
mod income_clock;
mod income_data;
mod input_book;
mod input_data;
mod loadout;
mod loadout_setup;
mod map_data;
mod map_markers;
mod map_player;
mod map_player_data;
mod map_unit;
mod map_victory;
mod marker;
mod marker_spec;
mod marker_tag;
mod match_camera;
mod match_caption;
mod match_cues;
mod match_end;
mod match_fade;
mod match_mix;
mod match_mode;
mod match_music;
mod match_picks;
mod match_stage;
mod match_tallies;
mod mode_api;
mod mode_call;
mod mode_core;
mod mode_ctx;
mod mode_data;
mod mode_effect;
mod mode_hooks;
mod mode_input;
mod mode_inputs;
mod mode_load;
mod mode_map;
mod mode_music_id;
mod mode_queue;
mod mode_schema;
mod mode_script;
mod mode_setup;
mod mode_sound_id;
mod mode_spec;
mod mode_state;
mod mode_teams;
mod mode_units;
mod mode_world;
mod offer;
mod option_data;
mod option_picks;
mod option_value;
mod out_of_play_marks;
mod placed_unit;
mod player_control;
mod player_slot_pick;
mod player_slot_picks;
mod player_state;
mod player_state_access;
mod player_states;
mod players_data;
mod recent_log;
mod region_data;
mod region_visits;
mod relation_data;
mod resource_effect_data;
mod result_handle;
mod roster;
mod save_asked;
mod saves_data;
mod slot_teams;
mod spawn_group;
mod steal_effect_data;
mod tallies;
mod tally_book;
mod tally_data;
mod tally_id;
mod team_data;
mod team_manifest;
mod team_pick;
mod timer_id;
mod timers;
mod type_income;
mod unanswered_player_slot_events;
mod victory;
mod victory_data;

pub use crate::bounty_book::BountyBook;
pub use crate::bounty_data::{BountyData, ModeBountyData, Pays};
pub use crate::bounty_share::BountyShare;
pub use crate::bounty_share_effect_data::BountyShareEffectData;
pub use crate::calls::Calls;
pub use crate::caption_id::CaptionId;
pub use crate::choice_data::{ChoiceData, Offers};
pub use crate::choice_id::ChoiceId;
pub use crate::choices::Choices;
pub use crate::error::{
    BountyError, HostPickError, IncomeError, ModeDataError, ModeError, ModeRefusal,
    OptionDataError, OptionValueError, PickError, PlayerSlotPickError, PlayerSlotPickTextError,
    TallyError, TeamPickError, TeamPickTextError, TimersFull,
};
pub use crate::host_picks::HostPicks;
pub use crate::income_clock::{CaptureBonus, IncomeClock};
pub use crate::income_data::{IncomeData, IncomePays};
pub use crate::input_book::InputBook;
pub use crate::input_data::InputData;
pub use crate::loadout_setup::LoadoutSetup;
pub use crate::map_data::{MapData, MapPatch, MapSeed, MarkerData, PlacedUnitData};
pub use crate::map_markers::MapMarkers;
pub use crate::map_player::MapPlayer;
pub use crate::map_player_data::{MapPlayerData, MapPlays};
pub use crate::map_victory::MapVictory;
pub use crate::marker::{Marker, MarkerInfo, MarkerRegion};
pub use crate::marker_spec::MarkerSpec;
pub use crate::marker_tag::MarkerTag;
pub use crate::match_camera::{
    CameraChange, CameraFacing, CameraPlace, CameraSpan, CameraSpot, MatchCamera,
};
pub use crate::match_caption::MatchCaption;
pub use crate::match_cues::{Cue, CueTremor, MatchCues, MinimapMark};
pub use crate::match_end::{MatchEnd, MatchResult};
pub use crate::match_fade::{FadeBlend, MatchFade};
pub use crate::match_mix::{MatchMix, MixPart, SoundVolume};
pub use crate::match_mode::MatchMode;
pub use crate::match_music::MatchMusic;
pub use crate::match_picks::MatchPicks;
pub use crate::match_stage::{MatchStage, StageFade, WreckTimes};
pub use crate::match_tallies::MatchTallies;
pub use crate::mode_core::ModeCore;
pub use crate::mode_data::{InputType, ListEntry, ModeData, ModeParam, ModePatch, ModeSeed};
pub use crate::mode_input::{InputValue, ModeInput};
pub use crate::mode_inputs::ModeInputs;
pub use crate::mode_load::ModeLoad;
pub use crate::mode_map::{MapInput, MapRails, ModeMap};
pub use crate::mode_music_id::ModeMusicId;
pub use crate::mode_queue::{ModeQueue, ModeQueues};
pub use crate::mode_setup::ModeSetup;
pub use crate::mode_sound_id::ModeSoundId;
pub use crate::mode_spec::{MapStart, ModeSpec, SpecLoad};
pub use crate::mode_state::{ModeAudience, ModeState};
pub use crate::mode_teams::ModeTeams;
pub use crate::mode_units::ModeUnits;
pub use crate::mode_world::ModeWorld;
pub use crate::offer::Offer;
pub use crate::option_data::OptionData;
pub use crate::option_picks::OptionPicks;
pub use crate::option_value::OptionValue;
pub use crate::placed_unit::PlacedUnit;
pub use crate::player_control::PlayerControl;
pub use crate::player_slot_pick::PlayerSlotPick;
pub use crate::player_slot_picks::PlayerSlotPicks;
pub use crate::player_state::{PlayerAudience, PlayerState};
pub use crate::players_data::PlayersData;
pub use crate::recent_log::{Logged, RecentLog};
pub use crate::region_data::RegionData;
pub use crate::region_visits::RegionVisits;
pub use crate::relation_data::RelationData;
pub use crate::resource_effect_data::ResourceEffectData;
pub use crate::saves_data::{SaveBy, SavesData};
pub use crate::slot_teams::SlotTeams;
pub use crate::steal_effect_data::StealEffectData;
pub use crate::tallies::Tallies;
pub use crate::tally_book::TallyBook;
pub use crate::tally_data::{EarnedData, ModeTalliesData, TallyCounts, TallyData};
pub use crate::tally_id::TallyId;
pub use crate::team_data::TeamData;
pub use crate::team_manifest::TeamManifest;
pub use crate::team_pick::TeamPick;
pub use crate::timer_id::TimerId;
pub use crate::timers::{Firing, Timer, TimerStart, Timers};
pub use crate::unanswered_player_slot_events::UnansweredPlayerSlotEvents;
pub use crate::victory::{VictoryBook, VictoryHolders};
pub use crate::victory_data::{Defeat, VictoryData};

/// The scripted part of the mode of a match: the core's rules above the capabilities, which a
/// match that runs scripts installs after them, once its scripts compile; `ModeCore` is the part
/// every match installs.
#[derive(Debug)]
pub struct Mode;

/// The mode's steps.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash, EnumAll)]
pub enum ModeSystems {
    /// The tick's mode inputs run its script, once the tick started and before any order or upkeep
    /// of a unit.
    Inputs,
    /// Once the trains spawned: the tick's deaths end players and the match, then pay their
    /// bounties.
    Deaths,
    /// Then the units of an income pay their owners.
    Income,
    /// Then the units of the regions the mode watches are found, before any hook asks who came and
    /// who left.
    Regions,
    /// Then the player slots' events and the due timers run the mode's hooks, which read how the
    /// match ended.
    Hooks,
    /// Then the queues of events the modules declare run theirs, in the order the modules
    /// declare them.
    Events,
    /// The players out of play are counted again.
    OutOfPlay,
}

impl ModuleSystems for ModeSystems {
    const ALL: &'static [Self] = &Self::ALL;

    fn place(self) -> SetPlace {
        match self {
            // Before the units' upkeep at the inputs, as before any order.
            Self::Inputs => (SetPlace::stage(SimSystems::Inputs).after(UnitsSystems::Begin))
                .before(CombatSystems::StreakAtInputs)
                .before(ActionsSystems::Toggle),
            Self::Deaths => SetPlace::stage(SimSystems::Mode)
                .after(ProductionSystems::Finish)
                .after(VisionSystems::Hide),
            Self::Income => SetPlace::stage(SimSystems::Mode).after(Self::Deaths),
            Self::Regions => SetPlace::stage(SimSystems::Mode).after(Self::Income),
            Self::Hooks => SetPlace::stage(SimSystems::Mode).after(Self::Regions),
            Self::Events => SetPlace::stage(SimSystems::Mode).after(Self::Hooks),
            Self::OutOfPlay => SetPlace::at(UnitsSystems::End),
        }
    }
}

impl Module for Mode {
    const CAPABILITY: Option<Capability> = Some(Capability::Mode);
    const NEEDS: &'static [Capability] = &[];
    const USES: &'static [Capability] = &[
        Capability::Combat,
        Capability::Navigation,
        Capability::Production,
        Capability::Stats,
        Capability::Vision,
    ];
    type Systems = ModeSystems;

    fn declare<D: Declarations>(d: &mut D) {
        d.callback::<Weighers>(
            (),
            Weigh {
                damage: Calls::weigh_damage,
                heal: Calls::weigh_heal,
            },
        );
        d.component::<ModeState<AudienceNone>>();
        d.component::<ModeState<AudienceAll>>();
        d.component::<MatchPicks>();
        d.component::<MatchCues>();
        d.component::<MatchMix>();
        d.component::<MatchMusic>();
        d.component::<MatchCaption>();
        d.component::<MatchFade>();
        d.component::<MatchCamera>();
        d.component::<MatchStage>();
        d.component::<PlayerState<AudienceNone>>();
        d.component::<PlayerState<AudienceOwner>>();
        d.component::<PlayerState<AudienceTeam>>();
        d.component::<PlayerState<AudienceAll>>();
        d.resource::<Choices>();
        d.resource::<Timers>();
        d.resource::<VictoryHolders>();
        d.resource::<Tallies>();
        d.resource::<RegionVisits>();
        d.resource::<UnansweredPlayerSlotEvents>();
        d.report::<SaveAsked>();
        d.loaded::<MatchMode>();
        d.rule(Self::limits_picked);
        // The mode registers production's limits, as only its load knows the picks they take, and
        // production may be out of the match.
        d.component::<TypeLimits>();
        d.part::<MatchEntity, TypeLimits>(|at| {
            let limits = &at.world().resource::<MatchMode>().limits;
            Some(limits.clone()).filter(|limits| *limits != TypeLimits::default())
        });
        d.check::<Player>(Self::players_spawned);
        d.part::<MatchEntity, Relations>(|at| {
            Some(at.world().resource::<MatchMode>().relations.clone())
        });
        d.part::<MatchEntity, ModeState<AudienceNone>>(ModeState::spawned);
        d.part::<MatchEntity, ModeState<AudienceAll>>(ModeState::spawned);
        d.part::<MatchEntity, MatchCues>(|_| Some(MatchCues::default()));
        d.part::<MatchEntity, MatchPicks>(|at| {
            let book = at.world().resource::<MatchMode>();
            let choices = at.world().resource::<Choices>();
            Some(MatchPicks::of(&book.choices, choices))
        });
        d.part::<Player, PlayerState<AudienceNone>>(PlayerState::spawned);
        d.part::<Player, PlayerState<AudienceOwner>>(PlayerState::spawned);
        d.part::<Player, PlayerState<AudienceTeam>>(PlayerState::spawned);
        d.part::<Player, PlayerState<AudienceAll>>(PlayerState::spawned);
        d.component::<IncomeClock>();
        d.timed::<IncomeClock>();
        d.callback::<LeaveCallbacks>(Capability::Mode, IncomeClock::leave);
        d.part::<UnitEntity, IncomeClock>(|at| {
            let income = at.of_type::<TypeIncome>()?;
            let now = at.world().resource::<SimTick>().start();
            Some(IncomeClock::spawned(now, income))
        });
        d.component::<BountyShare>();
        d.part::<Player, BountyShare>(|at| {
            let start = at.world().resource::<BountyBook>().start();
            start.map(BountyShare)
        });
        d.listed::<ResourceEffectData>();
        d.listed::<StealEffectData>();
        d.listed::<BountyShareEffectData>();
        d.api(ModeApi::register);
        d.hook::<OnMatchStart>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnInput>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnTimer>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnPlayerJoin>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnPlayerLeave>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnGenerate>(Status::Planned);
        d.hook::<OnSystem>(Status::Planned);
        d.plan_hook::<OnQuestStage>(PlannedCapability::Quests);
    }

    /// Adds the mode's hooks to a match: in Inputs, the players' mode inputs run
    /// `on_input`; in Mode, the tick's joins and leaves run `on_player_join` and
    /// `on_player_leave`, and due timers run `on_timer`, or fire with no call in a mode without
    /// it; then each queue of events a module declares runs its hooks, in the order the modules
    /// declare them, or clears in a mode without them. Each hook's system installs only in a mode
    /// whose script defines its hook, a fact of the load; `Mode::load` gives them the mode they
    /// run.
    fn install(cx: &mut InstallCx<'_, Self::Systems>) {
        let book = cx.book::<ScriptBook>();
        let book = book.expect("a match that runs its mode holds its scripts' hooks");
        let hooks = cx.mode_scripts().map_or_else(HookSet::default, |listed| {
            book.defines_any(listed, ScriptRole::Mode)
        });
        // The load refuses a victory and a bounty in a match without combat, whose deaths they
        // read.
        let deaths = cx.has(Capability::Combat);
        if deaths
            && cx
                .book::<VictoryBook>()
                .and_then(|book| book.victory())
                .is_some()
        {
            cx.add(ModeSystems::Deaths, Victory::follow);
        }
        if deaths
            && cx
                .book::<BountyBook>()
                .and_then(BountyBook::bounty)
                .is_some()
        {
            cx.add(ModeSystems::Deaths, Bounty::pay.after(Victory::follow));
        }
        if cx.book::<TallyBook>().is_some_and(|book| !book.is_empty()) {
            cx.add(
                ModeSystems::Deaths,
                Tallies::count_tick.before(Victory::follow),
            );
        }
        let incomes = cx.book::<ById<UnitType, TypeIncome>>();
        if incomes.is_some_and(|incomes| !incomes.is_empty()) {
            cx.add(ModeSystems::Income, IncomeClock::pay);
        }
        let regions = cx.book::<RegionBook>();
        if regions.is_some_and(|regions| regions.watched().next().is_some()) {
            cx.add(ModeSystems::Regions, RegionVisits::follow);
        }
        let defines = |hook| hooks.contains(hook);
        let timers = (ModeHooks::run_timers, ModeHooks::fire_timers);
        if defines(Hook::of::<OnInput>()) {
            cx.add(ModeSystems::Inputs, ModeHooks::mode_inputs);
        }
        let player_slot_events = ModeHooks::answer::<UnansweredPlayerSlotEvents>;
        if UnansweredPlayerSlotEvents::HOOKS
            .iter()
            .any(|&hook| defines(hook))
        {
            cx.add(
                ModeSystems::Hooks,
                player_slot_events.before(timers.0).before(timers.1),
            );
        }
        if defines(Hook::of::<OnTimer>()) {
            cx.add(ModeSystems::Hooks, timers.0);
        } else {
            cx.add(ModeSystems::Hooks, timers.1);
        }
        cx.add(ModeSystems::OutOfPlay, OutOfPlayMarks::refresh);
        let queues: Vec<ModeQueue> = cx
            .declared::<ModeQueues>()
            .map_or_else(Vec::new, |queues| queues.iter().collect());
        let mut before = None;
        for queue in queues {
            queue.add(cx, &hooks, before);
            before = Some(queue);
        }
    }
}

impl Mode {
    /// Spawns the map's unit `at` in `batch` with `parts`, dead from the start when `dead` says so:
    /// of no life, as a unit that died stands, though no death took it, so no record, no death
    /// action and no way of a death (04-capabilities/00-overview.md, A placement may stand dead).
    fn place(
        batch: &mut SpawnBatch<'_>,
        (at, dead): (SpawnAt, bool),
        parts: impl Bundle<Effect: NoBundleEffect>,
    ) {
        if !dead {
            batch.unit(at, parts);
            return;
        }
        let entity = batch.unit(at, (parts, Dead));
        if let Some(mut life) = batch.world().get_mut::<Life>(entity) {
            let all = life.current();
            life.take(all);
        }
    }

    /// Loads the mode of `setup` into a match whose capabilities, mode and books are installed and
    /// whose unit types, abilities and AI and the map's pathing grid are loaded, with what `inputs`
    /// takes from the books: its teams, and the units the mode spawns. Each player
    /// slot's choices start as its host picked them, so the start reads them (08-sessions.md, The
    /// terms hold each player slot's picks).
    pub fn load(world: &mut World, setup: ModeSetup<'_>, inputs: ModeInputs) {
        let ModeInputs { units, load } = inputs;
        let ModeLoad { map, loadout_ranks } = load;
        let ModeMap {
            teams,
            relations,
            placed,
            markers,
            regions: _,
            players,
        } = map;
        // The map's units take their ids at the load, before any unit spawns, so a script reads
        // each one's id as the start spawns it.
        let count = u64::try_from(placed.len()).expect("a map's units count in u64");
        let first = world.resource_mut::<IdAllocator>().allocate_run(count);
        let names = world.resource::<MatchNames>().clone();
        let tags = names.tables().table::<MarkerTag>();
        let tags = tags.expect("the mode declares its marker tags");
        let paths = world
            .get_resource::<NavigationBook>()
            .map(|book| &book.paths);
        let path_names = paths.into_iter().flat_map(|paths| paths.names().texts());
        let bounds = world.resource::<MapBook>().bounds;
        let parts = GameMapParts {
            markers: markers.as_slice(),
            regions: world.resource::<RegionBook>(),
            tags,
            placed: &placed,
            first,
            players: &players,
            bounds,
            data: setup.map_data.cloned(),
        };
        let map = GameMap::new(path_names.map(ScriptText::from), parts);
        let script = ModeScript::new(setup.data, &setup.picks.options, map);
        let (data, player_slot_picks) = (setup.data, &setup.picks.player_slots);
        let start = MapStart {
            teams,
            placed,
            first,
            relations,
            players,
        };
        let load = SpecLoad {
            start,
            units,
            loadout_ranks,
            scripts: world.resource::<ScriptBook>(),
            bodies: world.resource::<ById<UnitType, BodyForm>>(),
            walkers: world.get_resource::<ById<UnitType, Walker>>(),
            slots: world.resource::<ById<UnitType, ActionSlots>>(),
            bounty: world.resource::<BountyBook>().bounty().is_some(),
            gains: world.resource::<TallyBook>().gains(),
            limits: Self::limits(world, &setup),
        };
        let book = ModeSpec::new(setup, load);
        world.insert_resource(names.with_teams(Arc::clone(&book.teams)));
        let players = usize::try_from(book.teams.players()).expect("a player count fits usize");
        let mut choices = Choices::empty(&book.choices, players);
        for picked in player_slot_picks.picked(&data.choices) {
            let choice = book.choices.listed().nth(picked.listed);
            let choice =
                choice.expect("a player slot pick is of one of the mode's choices of values");
            let offer = Offer::new(usize::from(picked.place));
            choices.choose(&book.choices, picked.player_slot, choice, &[offer]);
        }
        world.insert_resource(choices);
        let ctx = world.non_send::<Ctx>().clone();
        let book = Arc::new(book);
        ctx.frame()
            .add_params(ModeCall::new(Arc::clone(&book), script));
        world.insert_resource(MatchMode(Arc::clone(&book)));
    }

    /// The most units of each key of the limits a player holds, each option's of its pick in
    /// `setup`, as `limits_picked` checked it; none in a match with no production.
    fn limits(world: &World, setup: &ModeSetup<'_>) -> TypeLimits {
        let Some(book) = world.get_resource::<LimitBook>() else {
            return TypeLimits::default();
        };
        let picks = setup.picks.options.values(&setup.data.options);
        let picks: Vec<_> = picks.collect();
        TypeLimits::of(book, |option| {
            let picked = picks.iter().find(|(name, _)| *name == option);
            let value = picked.expect("the load checked each limit's option").1;
            Self::limit_count(value).expect("the load checked each limit's values")
        })
    }

    /// The count a value of a limit's option gives: a whole one, of a `u32`.
    fn limit_count(value: Scalar) -> Option<u32> {
        match value {
            Scalar::Int(value) => u32::try_from(value).ok(),
            Scalar::Decimal(_) => None,
        }
    }

    /// The rule of the limits of options: each names an option of the mode, each of whose values
    /// is a whole count (04-capabilities/production.md, A type may be limited).
    fn limits_picked(cx: &BookCx<'_>) -> Result<(), BookError> {
        let (Some(data), Some(book)) = (cx.given::<ModeData>(), cx.book_if::<LimitBook>()?) else {
            return Ok(());
        };
        for limit in book.keys() {
            let LimitData::Option(option) = limit else {
                continue;
            };
            let values = data.options.get(option).map(OptionData::values);
            let counts = values.is_some_and(|values| {
                values
                    .iter()
                    .all(|&value| Self::limit_count(value).is_some())
            });
            if !counts {
                let at = BookAt::mode(BookPlace::Section(ModeLimitsData::KEY));
                return Err(at.rule(ModeDataError::LimitOption(option.clone())));
            }
        }
        Ok(())
    }

    /// Whether each player slot of the session has its entity, as the mode's start spawns them, so
    /// no call finds one missing.
    fn players_spawned(world: &World) -> Result<(), Breach> {
        let players = world.resource::<MatchMode>().teams.players();
        let held = (0..players)
            .map(PlayerSlot::new)
            .all(|player_slot| world.player_entity(player_slot).is_some());
        Breach::of_match(held)
    }

    /// Starts the match, before its first tick: the players spawn, each player slot held or open as
    /// `holders` gives it, one for each player slot in order; the map's placed units spawn, on
    /// their paths, walking them as they name, or their rails; then `on_match_start` runs, and the
    /// victory counts the players that hold a unit of its tag. A timer it sets counts from the
    /// start. An error when the call fails: a match its mode cannot start would run without its
    /// rules.
    pub fn start(world: &mut World, holders: &[PlayerSlotHolder]) -> Result<(), CallError> {
        let book = world.resource::<MatchMode>().clone();
        let teams = &book.teams;
        assert_eq!(
            holders.len(),
            usize::try_from(teams.players()).expect("player slots fit usize"),
            "a start gives each player slot of the session its holder"
        );
        let player_slots = (0..teams.players()).map(PlayerSlot::new).zip(holders);
        Players::spawn_match(
            world,
            player_slots.map(|(player_slot, &holder)| StartingPlayerSlot {
                team: teams.of(player_slot).expect("every player has a team"),
                holder,
            }),
        );
        // The map's placed units are one batch: each stands before a capability reacts to any,
        // so the bodies that stand cost one update of what tracks them.
        Spawner::spawn_all(world, |batch| {
            for (place, placed) in (0..).zip(&book.placed) {
                let at = SpawnAt {
                    id: MapUnit::id_of(book.first, place),
                    unit_type: placed.unit_type,
                    side: Allegiance {
                        team: placed.team,
                        owner: placed.owner,
                    },
                    position: placed.position,
                    angle: placed.angle,
                    variation: placed.variation,
                };
                let dead = placed.dead;
                match (placed.path, placed.rail) {
                    (_, Some(railcar)) => {
                        let engine = MapUnit::id_of(book.first, railcar.engine);
                        Self::place(batch, (at, dead), railcar.parts(engine));
                    }
                    (None, None) => Self::place(batch, (at, dead), ()),
                    (Some(PlacedPath { path, from: None }), None) => {
                        Self::place(batch, (at, dead), OnPath::new(path));
                    }
                    (
                        Some(PlacedPath {
                            path,
                            from: Some(from),
                        }),
                        None,
                    ) => Self::place(batch, (at, dead), WalkerOnPath::new(path, from, at.id)),
                }
            }
        });
        if book.schema.hooks.contains(Hook::of::<OnMatchStart>()) {
            let now = world.resource::<SimTick>().start();
            Calls::scope(world, now, |call| {
                let ctx = call.ctx.clone();
                call.run::<OnMatchStart>(|| (ctx.clone(),))
            })?;
            // A save the start asked for is at the boundary before the first tick, its own time.
            if world.contains_resource::<SaveAsked>() {
                world.insert_resource(SaveAsked::new(now));
            }
        }
        Production::start(world);
        Victory::start(world);
        Ok(())
    }
}

#[cfg(feature = "internals")]
pub mod internals {
    #[expect(
        clippy::module_name_repetitions,
        reason = "a module's world trait for tests and benches is `<Module>WorldInternals` (AGENTS.md)"
    )]
    pub use crate::mode_world::internals::ModeWorldInternals;

    use bevy_ecs::entity::Entity;
    use bevy_ecs::world::World;
    use campfire_actions::Actions;
    use campfire_combat::{Damage, DamageCause, DamagePass, PassEntry};
    use campfire_common::PlayerSlot;
    use campfire_math::{Num, Vec3};
    use campfire_names::MatchNames;
    use campfire_navigation::{PathEnd, PathWalker};
    use campfire_players::PlayerSlotHolder;
    use campfire_script::FailureKind;
    use campfire_script::{
        ActionCast, CallError, CallStart, Ctx, ScriptFailures, ScriptValue, StateValue,
    };
    use campfire_sim::internals::SimWorldInternals;
    use campfire_sim::{
        EntityIndex, PlayerSlotEvent, PlayerSlotEventKind, Position, SimTick, SimWorld, StableId,
        TickInputs, UnreadCommand,
    };
    use campfire_stats::Stats;
    use campfire_units::{Owner, UnitsWorld};
    use campfire_values::{NameId, PackageIndex, PlayerView, Rank, Team, UnitType};

    use crate::Mode;
    use crate::marker_tag::MarkerTag;
    use crate::match_mode::MatchMode;
    use crate::mode_call::ModeCall;
    use crate::mode_ctx::ModeCtx;
    use crate::mode_input::{InputValue, ModeInput};
    use crate::mode_world::ModeWorld;

    /// A unit as a test of a match's start reads it: its id, where it stands, its team, and the
    /// end of a path it walks from.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SpawnedUnit {
        pub id: u64,
        pub position: Vec3,
        pub team: usize,
        pub walks_from: Option<PathEnd>,
    }

    /// The call a probe runs as: the mode's, a unit's AI's, a bot's, a cast of the mode's action
    /// it names, or a hook of the mode's modifier it names.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ProbeRole<'a> {
        Mode,
        Ai,
        Bot,
        Action(&'a str),
        Modifier(&'a str),
    }

    /// A marker a reader finds: of the tag `tag`, whose param `param` is the text `value`.
    #[derive(Debug, Clone, Copy)]
    pub struct MarkerOf<'a> {
        pub tag: &'a str,
        pub param: &'a str,
        pub value: &'a str,
    }

    impl Mode {
        /// The point of the marker `of` names, as the match's map holds it, which its mode's
        /// script reads; none for no such marker, or one of no point.
        pub fn marker_point(world: &World, of: MarkerOf<'_>) -> Option<Vec3> {
            let tag = world.resource::<MatchNames>().named::<MarkerTag>(of.tag)?;
            let ctx = world.non_send::<Ctx>();
            let frame = ctx.frame();
            frame.extension::<ModeCall>()?.map().point_of(tag, of)
        }

        /// Starts the match as `start` does, every player slot held.
        pub fn start_held(world: &mut World) -> Result<(), CallError> {
            Self::start(
                world,
                &vec![PlayerSlotHolder::Player; Self::player_slots(world)],
            )
        }

        /// How many player slots the session of the installed mode has.
        pub fn player_slots(world: &World) -> usize {
            let players = world.resource::<MatchMode>().teams.players();
            usize::try_from(players).expect("player slots fit usize")
        }

        /// Player `player_slot` picks `hero` by the mode's input `choice` in a tick: the hero it
        /// then owns.
        pub fn pick(world: &mut World, player_slot: u32, choice: &str, hero: &str) -> Entity {
            let input = ModeInput {
                name: choice,
                value: InputValue::String(hero),
            };
            Self::tick_inputs(world, &[(player_slot, input)]);
            let player = PlayerSlot::new(player_slot);
            let mut owned = world.query::<(Entity, &Owner)>();
            let mut heroes = owned
                .iter(world)
                .filter(|(_, owner)| owner.player_slot() == player);
            let (hero, _) = heroes.next().expect("the player picked a hero");
            assert!(heroes.next().is_none(), "the player owns one hero");
            hero
        }

        /// Runs a tick with `inputs`, each a player's player slot and a mode input.
        pub fn tick_inputs(world: &mut World, inputs: &[(u32, ModeInput<'_>)]) {
            let payloads = Self::input_payloads(inputs);
            world.step_with(&Self::sent(&payloads));
        }

        /// Runs a tick as `tick_inputs` does, and takes the commands nothing read, which a test
        /// that sends them asserts on.
        pub fn tick_inputs_unread(
            world: &mut World,
            inputs: &[(u32, ModeInput<'_>)],
        ) -> Vec<UnreadCommand> {
            let payloads = Self::input_payloads(inputs);
            world.step_with_unread(&Self::sent(&payloads))
        }

        /// The payload of each of `inputs`, by its player slot.
        fn input_payloads(inputs: &[(u32, ModeInput<'_>)]) -> Vec<(PlayerSlot, Vec<u8>)> {
            let mut body = Vec::new();
            let mut payload = |input: &ModeInput<'_>| {
                let mut payload = Vec::new();
                input.write_payload(&mut body, &mut payload);
                payload
            };
            inputs
                .iter()
                .map(|(player_slot, input)| (PlayerSlot::new(*player_slot), payload(input)))
                .collect()
        }

        /// `payloads` as a tick takes them.
        fn sent(payloads: &[(PlayerSlot, Vec<u8>)]) -> Vec<(PlayerSlot, &[u8])> {
            payloads
                .iter()
                .map(|(player_slot, payload)| (*player_slot, payload.as_slice()))
                .collect()
        }

        /// Runs a tick in which the session logged `events`, each a player's join or leave.
        pub fn tick_player_slots(world: &mut World, events: &[(u32, PlayerSlotEventKind)]) {
            for &(player_slot, kind) in events {
                let player_slot = PlayerSlot::new(player_slot);
                let mut inputs = world.resource_mut::<TickInputs>();
                inputs.push_player_slot_event(PlayerSlotEvent { player_slot, kind });
            }
            world.step();
        }

        /// Unit `id`.
        pub fn entity_by_id(world: &World, id: u64) -> Entity {
            let mut units = world.resource::<EntityIndex>().iter();
            units.find(|(unit, _)| unit.get() == id).unwrap().1
        }

        /// The state field `name`: the state holds the fields in the order of their names.
        pub fn field(world: &World, name: &str) -> StateValue {
            let ctx = world.non_send::<Ctx>();
            let at = ctx
                .mode_spec()
                .unwrap()
                .schema
                .state
                .field(name)
                .unwrap()
                .index();
            world.mode_state()[at].clone()
        }

        /// Each unit of the match, by stable id.
        pub fn spawned_units(world: &World) -> Vec<SpawnedUnit> {
            world
                .resource::<EntityIndex>()
                .iter()
                .filter(|&(_, entity)| world.entity(entity).contains::<UnitType>())
                .map(|(id, entity)| {
                    let unit = world.entity(entity);
                    SpawnedUnit {
                        id: id.get(),
                        position: unit.get::<Position>().unwrap().get(),
                        team: unit.get::<Team>().unwrap().index(),
                        walks_from: unit.get::<PathWalker>().map(|walker| walker.walks_from()),
                    }
                })
                .collect()
        }

        /// Takes the kind of each of the tick's failed calls, which a test that makes them expects.
        pub fn failures(world: &mut World) -> Vec<FailureKind> {
            let failures = world.resource_mut::<ScriptFailures>().take_calls();
            failures.into_iter().map(|failure| failure.kind).collect()
        }

        /// Queues `amount` of damage of the kind `kind` from `source` to `target`, dealt by
        /// `cause`.
        pub fn damage_of_kind(
            world: &mut World,
            source: Option<StableId>,
            target: StableId,
            amount: i64,
            kind: &str,
            cause: DamageCause,
        ) {
            let kind = world
                .resource::<MatchNames>()
                .named(kind)
                .expect("the mode names the damage kind");
            DamagePass::queue(
                world,
                PassEntry::Damage(Damage {
                    source,
                    target,
                    amount: Num::int(amount),
                    kind,
                    cause,
                    action: None,
                    depth: 0,
                    hit: None,
                }),
            );
        }

        /// Runs `probe(ctx, unit)` of `source` as a call of `role`, acting as `actor` but in the
        /// mode's, then applies its effects: what it returned, or why it failed.
        pub fn probe_as(
            world: &mut World,
            source: &str,
            role: ProbeRole<'_>,
            actor: StableId,
            id: StableId,
        ) -> Result<ScriptValue, CallError> {
            let ctx = world.non_send::<Ctx>().clone();
            ctx.view().read(world);
            let now = world.resource::<SimTick>().start();
            match role {
                ProbeRole::Mode => {
                    let place = world.resource::<MatchMode>().schema.mode;
                    let start = CallStart::listed(place, now);
                    ctx.begin_alone(world, start).unwrap();
                }
                ProbeRole::Ai => ctx
                    .begin_alone(world, CallStart::think(actor, PackageIndex::MODE, now))
                    .unwrap(),
                ProbeRole::Bot => {
                    let player_slot = PlayerSlot::new(0);
                    let team = world
                        .team_of(player_slot)
                        .expect("player slot 0 plays the mode");
                    let player = PlayerView {
                        player_slot,
                        team,
                        out: false,
                    };
                    ctx.begin_alone(world, CallStart::bot(player, now)).unwrap();
                }
                ProbeRole::Action(action) => {
                    let action = Actions::named(world, PackageIndex::MODE, action).unwrap();
                    let cast = ActionCast {
                        action,
                        rank: Rank::FIRST,
                        caster: actor,
                        allegiance: world.allegiance_of(actor).unwrap(),
                        package: PackageIndex::MODE,
                    };
                    let start = CallStart::cast(cast, now);
                    ctx.begin_alone(world, start).unwrap();
                }
                ProbeRole::Modifier(modifier) => {
                    let modifier = Stats::modifier(world, PackageIndex::MODE, modifier).unwrap();
                    let start = CallStart {
                        acting: Some(actor),
                        ..CallStart::hook(modifier, PackageIndex::MODE, 1, now)
                    };
                    ctx.begin_alone(world, start).unwrap();
                }
            }
            let handle = ctx.view().unit(id).unwrap();
            let returned = ScriptValue::probe(world, source, (ctx.clone(), handle))?;
            ctx.apply(world);
            Ok(returned)
        }
    }
}
