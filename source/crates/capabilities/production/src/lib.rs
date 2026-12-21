// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]
#![expect(
    clippy::type_complexity,
    reason = "a Bevy query names its data and its filters in one type"
)]

use bevy_ecs::entity::Entity;
use bevy_ecs::schedule::{IntoScheduleConfigs, ScheduleConfigs, SystemSet};
use bevy_ecs::system::ScheduleSystem;
use bevy_ecs::world::World;
use campfire_actions::ActionsSystems;
use campfire_common::EnumAll;
use campfire_declarations::{
    ById, ClientForm, Declarations, InstallCx, Module, ModuleSystems, ServerForm, SetPlace,
};
use campfire_players::{DroppedOrders, GainKind, Player, PlayersWorld};
use campfire_script::{ApiVersion, EventPhase, Status};
use campfire_sim::{Capability, SimEdgeSystems, SimSystems, SimTick, SimWorld, StableId};
use campfire_stats::{ModifierAppliers, StatsSystems};
use campfire_units::{
    AtWork, BodyUnit, Leader, LeaveCallbacks, LeaveCause, LivingSpawns, OpenCellRun, Owner,
    SpawnCallbacks, SpawnOf, TieDriver, UnitGrid, UnitTypes, UnitsSystems,
};
use campfire_values::{ActionId, Block, EngineTag, TagProperties, UnitType};
use campfire_vision::{TeamSight, VisionSystems};

use crate::docks::Docks;
use crate::drives::Drives;
use crate::followers::Followers;
use crate::held_places::ProducerPlaces;
use crate::holdings::Holdings;
use crate::kept_spawns::KeptSpawns;
use crate::leaders::Leaders;
use crate::played_starts::PlayedStarts;
use crate::power_count::PowerCount;
use crate::production_column::RowReads;
use crate::rebuild_of::RebuildOf;
use crate::repairs::Repairs;
use crate::sales::Sales;

mod activity;
mod book_builders;
mod build_book;
mod build_data;
mod build_places;
mod build_start;
mod builder;
mod completed_sites;
mod construct_data;
mod construction;
mod dock_data;
mod dock_spec;
mod docker;
mod docking;
mod docks;
mod door_times;
mod doors;
mod doors_data;
mod drive_data;
mod drive_spec;
mod driven_data;
mod driven_spec;
mod drives;
mod driving;
mod drop_off_data;
mod error;
mod flattens;
mod flattens_data;
mod follow_data;
mod follow_spec;
mod follower;
mod followers;
mod frame_point;
mod gather_data;
mod gather_dock;
mod gather_loop;
mod gather_spec;
mod gatherer;
mod held_places;
mod holdings;
mod kept_spawns;
mod leaders;
mod limit_book;
mod limit_check;
mod made_at;
mod made_units;
mod mode_limits_data;
mod mode_power_data;
mod mode_supply_data;
mod node;
mod node_book;
mod node_data;
mod order_dues;
mod orders_form;
mod outage_effect_data;
mod placement;
mod placement_data;
mod played_starts;
mod player_limits;
mod player_power;
mod player_supply;
mod power_book;
mod power_count;
mod power_outage;
mod power_speed;
mod prices;
mod producer_spec;
mod production_api;
mod production_books;
mod production_column;
mod production_data;
mod production_directive;
mod production_drop_cause;
mod production_effect;
mod production_orders;
mod queue_pace;
mod queued_spec;
mod rally;
mod rally_target;
mod rebuild_data;
mod rebuild_of;
mod rebuild_spec;
mod rebuilding;
mod repair_data;
mod repair_spec;
mod repair_wait;
mod repairer;
mod repairing;
mod repairs;
mod requirement_book;
mod requires_data;
mod research_check;
mod research_data;
mod research_spec;
mod resource_set;
mod sales;
mod search_order;
mod sell_data;
mod site;
mod sold;
mod spawn_spec;
mod spawns_data;
mod start_checks;
mod start_cost;
mod supply;
mod supply_book;
mod supply_cost_book;
mod supply_data;
mod train_data;
mod train_exit;
mod train_queue;
mod train_spec;
mod trained_units;
mod trains;
mod type_limit_data;
mod type_limits;

pub use crate::activity::{Activity, ActivityParts, ActivityQuery};
pub use crate::build_book::{BuildBook, BuildSpec, NewBuild, PlacementCheck, Style};
pub use crate::build_data::BuildData;
pub use crate::build_places::{BuildPlaces, PlaceSearch};
pub use crate::build_start::BuildStart;
pub use crate::builder::{BuildOrder, Builder};
pub use crate::completed_sites::{CompletedSites, OnSiteComplete};
pub use crate::construct_data::ConstructData;
pub use crate::construction::Construction;
pub use crate::construction::step::{StartingBuild, Step};
pub use crate::dock_data::DockData;
pub use crate::dock_spec::DockSpec;
pub use crate::docker::{DockOrder, Docker};
pub use crate::docking::{DockAim, Docking};
pub use crate::door_times::DoorTimes;
pub use crate::doors::{DoorPhase, Doors, OpenedDoor};
pub use crate::doors_data::DoorsData;
pub use crate::drive_data::{DriveData, DriveFastData};
pub use crate::drive_spec::{DriveSpec, FastDrive};
pub use crate::driven_data::DrivenData;
pub use crate::driven_spec::DrivenSpec;
pub use crate::driving::Driving;
pub use crate::drop_off_data::DropOffData;
pub use crate::error::{PointPastBound, ProductionDataError, ProductionRefusal};
pub use crate::flattens::Flattens;
pub use crate::flattens_data::FlattensData;
pub use crate::follow_data::{FollowData, FollowGuardData, FollowMendData, FollowReachData};
pub use crate::follow_spec::FollowSpec;
pub use crate::follower::Follower;
pub use crate::frame_point::FramePoint;
pub use crate::gather_data::GatherData;
pub use crate::gather_dock::{DockDrive, GatherDock};
pub use crate::gather_loop::GatherLoop;
pub use crate::gather_loop::gather_view::GatherView;
pub use crate::gather_spec::GatherSpec;
pub use crate::gatherer::{ExitTo, GatherOrder, GatherStep, Gatherer, Load, NodeAt};
pub use crate::held_places::HeldPlaces;
pub use crate::limit_book::{LimitBook, LimitKey};
pub use crate::made_at::{MadeAt, Rehome};
pub use crate::made_units::MadeUnits;
pub use crate::mode_limits_data::{LimitData, ModeLimitsData};
pub use crate::mode_power_data::{EmptyPower, ModePowerData, ModePowerPatch, PowerSpeedData};
pub use crate::mode_supply_data::ModeSupplyData;
pub use crate::node::Node;
pub use crate::node_book::{CrippleSpec, NodeBook, NodeSpec};
pub use crate::node_data::{CrippleData, EmptyNode, NodeData};
pub use crate::outage_effect_data::OutageEffectData;
pub use crate::placement::{Placement, Placer};
pub use crate::placement_data::{PlacementData, PlacementRule};
pub use crate::player_limits::PlayerLimits;
pub use crate::player_power::PlayerPower;
pub use crate::player_supply::PlayerSupply;
pub use crate::power_book::PowerBook;
pub use crate::power_outage::PowerOutage;
pub use crate::power_speed::PowerSpeed;
pub use crate::prices::Prices;
pub use crate::producer_spec::ProducerSpec;
pub use crate::production_api::ProductionApi;
pub use crate::production_column::ProductionColumn;
pub use crate::production_data::{PlaceData, ProductionData};
pub use crate::production_directive::ProductionDirective;
pub use crate::production_drop_cause::ProductionDropCause;
pub use crate::production_orders::ProductionOrders;
pub use crate::queue_pace::QueuePace;
pub use crate::queued_spec::QueuedSpec;
pub use crate::rally::Rally;
pub use crate::rally_target::RallyTarget;
pub use crate::rebuild_data::RebuildData;
pub use crate::rebuild_spec::RebuildSpec;
pub use crate::rebuilding::Rebuilding;
pub use crate::repair_data::{RepairData, RepairIdleData, RepairRate};
pub use crate::repair_spec::{RepairIdle, RepairSpec};
pub use crate::repair_wait::RepairWait;
pub use crate::repairer::{RepairOrder, Repairer};
pub use crate::repairing::{RepairAim, Repairing};
pub use crate::requirement_book::{Required, RequirementBook};
pub use crate::requires_data::{RequiredUnit, RequiresData};
pub use crate::research_data::{ResearchData, ResearchHolder};
pub use crate::research_spec::ResearchSpec;
pub use crate::resource_set::ResourceSet;
pub use crate::search_order::SearchOrder;
pub use crate::sell_data::{SellData, SellSpec};
pub use crate::site::{Progressed, Site, SiteProgress, SiteStart};
pub use crate::sold::Sold;
pub use crate::spawn_spec::SpawnSpec;
pub use crate::spawns_data::SpawnsData;
pub use crate::start_checks::StartChecks;
pub use crate::start_cost::StartCost;
pub use crate::supply_book::SupplyBook;
pub use crate::supply_cost_book::{SupplyCostBook, SupplyUnit, UnitSupply};
pub use crate::supply_data::SupplyData;
pub use crate::train_data::TrainData;
pub use crate::train_queue::{HeadTimes, Queued, TrainQueue};
pub use crate::train_spec::TrainSpec;
pub use crate::trained_units::{OnUnitTrained, Trained, TrainedUnits};
pub use crate::trains::Trains;
pub use crate::type_limit_data::TypeLimitData;
pub use crate::type_limits::TypeLimits;

/// The `production` capability: units that train others, through a queue, within their player's
/// supply and requirements.
#[derive(Debug)]
pub struct Production;

/// The steps of `production`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash, EnumAll)]
pub enum ProductionSystems {
    /// Before the first stage: the holdings follow the units, so each script of the tick counts
    /// them, the first after a restore too.
    Count,
    /// The tick's orders cancel trains and builds, and set rally points.
    Commands,
    /// The build orders that changed are checked, after the orders apply.
    CheckBuilds,
    /// After the actions start: trains start, builds start, workers gather, followers follow and
    /// repairers repair.
    Start,
    /// Sites progress, and the trains whose time ended spawn.
    Finish,
    /// Each player's supply and power are counted again, and the emptied nodes go.
    Supply,
    /// After the inputs and before units think: each worker shows the order the tick's inputs
    /// gave it, for the idle scan.
    Ordered,
    /// After the actions run and before units move: each worker shows the order it holds, for
    /// what moves idle units aside as they move, and each unit its maker drives goes.
    Work,
    /// After the Mode stage's spawns and before vision: each leader stands at its spawns' centre.
    Lead,
    /// After the leaders stand and the stats refreshed, as the tick's units are where it leaves
    /// them: the repairers that stood idle wait, and those whose wait ended search for a unit to
    /// repair (04-capabilities/production.md, An idle builder repairs).
    Search,
}

impl ModuleSystems for ProductionSystems {
    const ALL: &'static [Self] = &Self::ALL;

    fn place(self) -> SetPlace {
        let inputs = || SetPlace::stage(SimSystems::Inputs);
        match self {
            // After the stats refreshed, as the holdings count power by them.
            Self::Count => SetPlace::gap(SimEdgeSystems::Start)
                .after(StatsSystems::Refresh(SimEdgeSystems::Start)),
            Self::Commands => SetPlace::at(ActionsSystems::Queue),
            // After the actions' last step of Inputs too, as a match without stats has no grant
            // to order through.
            Self::CheckBuilds => inputs()
                .after(ActionsSystems::HoldAtInputs)
                .after(StatsSystems::GrantAtInputs),
            Self::Start => SetPlace::stage(SimSystems::Act).after(ActionsSystems::Start),
            // After the stealth's pass, as both write the units' status tags.
            Self::Finish => SetPlace::stage(SimSystems::Mode).after(VisionSystems::Hide),
            Self::Supply => SetPlace::at(UnitsSystems::End),
            Self::Ordered => SetPlace::gap(SimEdgeSystems::After(SimSystems::Inputs)),
            // After the stats refreshed, as the drive reads its drivers' tags.
            Self::Work => SetPlace::gap(SimEdgeSystems::After(SimSystems::Act)).after(
                StatsSystems::Refresh(SimEdgeSystems::After(SimSystems::Act)),
            ),
            Self::Lead => SetPlace::gap(SimEdgeSystems::After(SimSystems::Mode)),
            // After the stats refreshed, as the search reads the life and tags they derive.
            Self::Search => SetPlace::gap(SimEdgeSystems::After(SimSystems::Mode))
                .after(Self::Lead)
                .after(StatsSystems::Refresh(SimEdgeSystems::After(
                    SimSystems::Mode,
                ))),
        }
    }
}

impl Module for Production {
    const CAPABILITY: Option<Capability> = Some(Capability::Production);
    const NEEDS: &'static [Capability] = &[];
    const USES: &'static [Capability] = &[Capability::Stats, Capability::Vision];
    type Systems = ProductionSystems;

    fn declare<D: Declarations>(d: &mut D) {
        d.section::<ProductionData>();
        d.section::<SpawnsData>();
        d.section::<RebuildData>();
        d.observer(ProductionOrders::ordered);
        d.section::<SupplyData>();
        d.section::<NodeData>();
        d.section::<DropOffData>();
        d.section::<ModeSupplyData>();
        d.section::<ModePowerData>();
        d.section::<TypeLimitData>();
        d.section::<ModeLimitsData>();

        d.removals::<Gatherer>();
        d.removals::<Site>();
        d.engine_tags(&[
            Self::CONSTRUCTING,
            Self::NODE,
            Self::DROP_OFF,
            Self::GATHERING,
            Self::BEING_BUILT,
            Self::REBUILDING,
            Self::REBUILDER,
        ]);
        d.component::<TrainQueue>();
        d.timed::<TrainQueue>();
        d.observer(TrainQueue::revived);
        d.cache::<Holdings>();
        d.cache::<PlayedStarts>();
        d.report::<DroppedOrders<ProductionDropCause>>();
        d.report::<MadeUnits>();
        d.cache::<SearchOrder>();
        d.observer(Holdings::inserted);
        d.observer(Holdings::removed);
        d.observer(Holdings::aged);
        d.derived_sent::<PlayerSupply>();
        d.server_part::<Player, PlayerSupply>();
        d.derived_sent::<PlayerPower>();
        d.server_part::<Player, PlayerPower>();
        d.component::<PowerOutage>();
        d.component::<Rally>();
        d.component::<HeldPlaces>();
        d.component::<Doors>();
        d.component::<MadeAt>();
        d.component::<Builder>();
        d.timed::<Builder>();
        d.derived::<AtWork>();
        d.server_part::<Builder, AtWork>();
        d.component::<Site>();
        d.component::<SiteProgress>();
        d.component::<Sold>();
        d.section::<SellData>();
        d.book::<ById<UnitType, SellSpec>>(SellSpec::book);
        d.component::<KeptSpawns>();
        d.timed::<KeptSpawns>();
        d.state::<BodyUnit, KeptSpawns>();
        d.component::<SpawnOf>();
        d.state::<BodyUnit, SpawnOf>();
        d.component::<LivingSpawns>();
        d.state::<BodyUnit, LivingSpawns>();
        d.component::<Leader>();
        d.callback::<SpawnCallbacks>(Capability::Production, Construction::spawned);
        d.callback::<LeaveCallbacks>(Capability::Production, Self::leave);
        d.resource::<TrainedUnits>();
        d.resource::<CompletedSites>();
        d.mode_events::<TrainedUnits>(EventPhase::Makes);
        d.mode_events::<CompletedSites>(EventPhase::Makes);
        d.hook::<OnUnitTrained>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnSiteComplete>(Status::Runs(ApiVersion::FIRST));
        d.component::<Node>();
        d.component::<Gatherer>();
        d.timed::<Gatherer>();
        d.server_part::<Gatherer, AtWork>();
        d.extend::<UnitTypes>(Self::tag_types);
        d.book::<ById<UnitType, ProducerSpec>>(ProducerSpec::book);
        d.book::<ById<UnitType, SpawnSpec>>(SpawnSpec::book);
        d.book::<ById<UnitType, RebuildSpec>>(RebuildSpec::book);
        d.listed::<TrainData>();
        d.listed::<ResearchData>();
        d.listed::<BuildData>();
        d.listed::<GatherData>();
        d.listed::<OutageEffectData>();
        d.book::<ById<ActionId, QueuedSpec>>(QueuedSpec::book);
        d.extend::<ModifierAppliers>(ResearchSpec::applied_ways);
        d.extend::<ModifierAppliers>(PowerBook::applied_ways);
        d.book::<ById<ActionId, GatherSpec>>(GatherSpec::book);
        d.book::<RequirementBook>(RequirementBook::build);
        d.book::<LimitBook>(LimitBook::build);
        d.book::<SupplyCostBook>(SupplyCostBook::build);
        d.book::<BuildBook>(BuildBook::build);
        d.book::<NodeBook>(NodeBook::build);
        d.book::<SupplyBook>(SupplyBook::build);
        d.book::<PowerBook>(PowerBook::build);
        d.rule(Self::rule);
        d.rule(Self::actions_rule);
        d.column::<ProductionColumn, RowReads>(ProductionColumn::fill_row);
        d.api(ProductionApi::register);
        d.book::<ById<UnitType, Builder>>(Builder::book);
        d.book::<ById<UnitType, Node>>(Node::book);
        d.book::<ById<UnitType, Gatherer>>(Gatherer::book);
        d.section::<RepairData>();
        d.book::<ById<UnitType, RepairSpec>>(RepairSpec::book);
        d.component::<Repairer>();
        d.timed::<Repairer>();
        d.server_part::<Repairer, AtWork>();
        d.component::<RepairWait>();
        d.timed::<RepairWait>();
        d.section::<DriveData>();
        d.book::<ById<UnitType, DriveSpec>>(DriveSpec::book);
        d.section::<DrivenData>();
        d.section::<FlattensData>();
        d.book::<ById<UnitType, Flattens>>(Flattens::book);
        d.book::<ById<UnitType, DrivenSpec>>(DrivenSpec::book);
        d.component::<Driving>();
        d.component::<Rebuilding>();
        d.timed::<Rebuilding>();
        d.component::<RebuildOf>();
        d.state::<BodyUnit, RebuildOf>();
        d.component::<TieDriver>();
        d.observer(Drives::ordered);
        d.section::<FollowData>();
        d.book::<ById<UnitType, FollowSpec>>(FollowSpec::book);
        d.component::<Follower>();
        d.timed::<Follower>();
        d.section::<DockData>();
        d.book::<ById<UnitType, DockSpec>>(DockSpec::book);
        d.book::<ById<UnitType, Docker>>(DockSpec::dockers);
        d.component::<Docker>();
        d.timed::<Docker>();
        d.server_part::<Docker, AtWork>();
        d.part::<BodyUnit, TrainQueue>(|at| {
            at.of_type::<ProducerSpec>().map(|_| TrainQueue::default())
        });
        d.part::<BodyUnit, Rally>(|at| at.of_type::<ProducerSpec>().map(|_| Rally::default()));
        // A producer of places holds each of them for the unit it makes there
        // (04-capabilities/production.md, A jet holds a place).
        d.part::<BodyUnit, HeldPlaces>(|at| {
            let spec = at.of_type::<ProducerSpec>()?;
            (!spec.places.is_empty()).then(|| HeldPlaces::free_of(spec.places.len()))
        });
        // A producer of doors starts with each closed (04-capabilities/production.md, A producer's
        // door opens before its unit leaves).
        d.part::<BodyUnit, Doors>(|at| {
            let doors = at.of_type::<ProducerSpec>()?.doors?;
            Some(Doors::closed(doors.count))
        });
        d.part::<BodyUnit, Builder>(|at| at.of_type::<Builder>().copied());
        d.part::<BodyUnit, Node>(|at| at.of_type::<Node>().copied());
        d.part::<BodyUnit, Gatherer>(|at| at.of_type::<Gatherer>().copied());
        d.part::<BodyUnit, Repairer>(|at| at.of_type::<RepairSpec>().map(|_| Repairer::default()));
        // A repairer of an idle search waits for it (04-capabilities/production.md, An idle builder
        // repairs).
        d.part::<BodyUnit, RepairWait>(|at| {
            at.of_type::<RepairSpec>()?
                .idle
                .map(|_| RepairWait::default())
        });
        d.part::<BodyUnit, Follower>(|at| at.of_type::<FollowSpec>().map(|_| Follower::default()));
        // A unit of a drive drives the units of a driven type tied to it, each of which goes from
        // its delay after its spawn on, on a server (04-capabilities/production.md, A tied unit may
        // be driven).
        d.part::<BodyUnit, TieDriver>(|at| at.of_type::<DriveSpec>().map(|_| TieDriver));
        d.part::<BodyUnit, Driving>(|at| {
            let now = at.world().get_resource::<SimTick>()?.start();
            let spec = at.of_type::<DrivenSpec>()?;
            Some(Driving::start(now.after(spec.delay)))
        });
        d.part::<BodyUnit, Docker>(|at| at.of_type::<Docker>().copied());
        // A unit of a rebuild waits for its first builder from its spawn, on a server
        // (04-capabilities/production.md, A hole rebuilds its building).
        d.part::<BodyUnit, Rebuilding>(|at| {
            let now = at.world().get_resource::<SimTick>()?.start();
            Some(Rebuilding::start(at.of_type::<RebuildSpec>()?, now))
        });
        d.part::<BodyUnit, Leader>(|at| {
            at.of_type::<SpawnSpec>()
                .filter(|spec| spec.led)
                .map(|_| Leader)
        });
    }

    /// Adds production to a match: in Inputs, the tick's orders cancel trains and builds, and, on
    /// the server, set rally points to points or the units its vision sees and start sales; in Act,
    /// after the other orders start, ordered trains pass their checks, pay, and join their unit's
    /// queue; in Mode, before the mode's hooks, the places of the units that died free, and the
    /// trains whose time ended spawn, a train of a producer of places waiting for a free one, and
    /// the sales whose time ended pay and remove their buildings, on the server. With navigation,
    /// which tests a box for room and walks a worker, construction and gathering too: in Inputs,
    /// the build and gather orders that changed are checked; in Act, after the trains, builds
    /// start, workers run their loops, repairers walk to their targets and hold them and dockers
    /// walk to their docks and dock there, the server healing what the repairers hold and what
    /// docked; in Mode, before the trains finish, sites grow; as the tick ends, the nodes that ran
    /// out despawn, each leader stands at its spawns' centre, a predicting client's too, and then
    /// the server's idle repairers search for a hurt unit. A player's supply, a node's end, and the
    /// units trains and builds spawn are the server's: a predicting client derives none, as it
    /// holds only the units its team sees, and its unit comes back by replication. A build's
    /// placement tests the units the server's vision sees, or, on a predicting client, the units it
    /// holds. On the server, a player spawns with its supply and its power, which the refreshes of
    /// a mode that counts them write in place, the power's giving or taking its player's shortage
    /// modifier; a client receives its own player's.
    fn install(cx: &mut InstallCx<'_, Self::Systems>) {
        cx.by_role(
            ProductionSystems::Commands,
            ProductionOrders::apply::<ServerForm>,
            ProductionOrders::apply::<ClientForm>,
        );
        cx.server(
            ProductionSystems::Finish,
            Sales::end_sales.before(Trains::finish_trains),
        );
        cx.server(ProductionSystems::Count, Holdings::refresh);
        cx.server(
            ProductionSystems::Count,
            PlayedStarts::refresh.after(Holdings::refresh),
        );
        if cx.book::<SupplyBook>().is_some_and(|book| book.counts()) {
            cx.server(ProductionSystems::Supply, PlayerSupply::refresh);
        }
        if cx.book::<PowerBook>().is_some_and(|book| book.counts()) {
            cx.server(ProductionSystems::Supply, PowerCount::refresh);
        }
        // A build places a box, which only the module that finds a walker's open cell tests for
        // room, and a worker walks.
        if cx.declared::<OpenCellRun>().is_none() {
            cx.by_role(
                ProductionSystems::Start,
                Trains::start_trains::<ServerForm>,
                Trains::start_trains::<ClientForm>,
            );
            cx.server(
                ProductionSystems::Finish,
                (Trains::free_places, Trains::finish_trains).chain(),
            );
            return;
        }
        cx.by_role(
            ProductionSystems::CheckBuilds,
            Self::check_builds::<ServerForm>(),
            Self::check_builds::<ClientForm>(),
        );
        cx.by_role(
            ProductionSystems::Start,
            Self::start_builds::<ServerForm>(),
            Self::start_builds::<ClientForm>(),
        );
        cx.server(
            ProductionSystems::Start,
            GatherLoop::cripple_nodes
                .after(GatherLoop::forget_dead_gathers)
                .before(GatherLoop::run::<ServerForm>),
        );
        cx.by_role(
            ProductionSystems::Finish,
            Construction::progress_sites::<ServerForm>,
            Construction::progress_sites::<ClientForm>,
        );
        cx.server(
            ProductionSystems::Finish,
            (Trains::free_places, Trains::finish_trains)
                .chain()
                .after(Construction::progress_sites::<ServerForm>),
        );
        cx.server(
            ProductionSystems::Finish,
            (
                KeptSpawns::follow_deaths,
                KeptSpawns::bring_back,
                Rebuilding::follow_deaths,
                Rebuilding::complete,
                Rebuilding::bring,
            )
                .chain()
                .after(Trains::finish_trains),
        );
        cx.server(ProductionSystems::Supply, GatherLoop::despawn_empty_nodes);
        cx.add(ProductionSystems::Lead, Leaders::centre);
        cx.server(
            ProductionSystems::Start,
            (Repairs::heal, Docks::heal).chain().after(Docks::run),
        );
        cx.server(
            ProductionSystems::Start,
            Followers::run
                .after(GatherLoop::tag_gatherers)
                .before(Repairs::forget_dead),
        );
        if cx
            .book::<ById<UnitType, DriveSpec>>()
            .is_some_and(|drives| !drives.is_empty())
        {
            cx.server(ProductionSystems::Work, Drives::drive);
        }
        cx.server(ProductionSystems::Ordered, Builder::show_work);
        cx.server(ProductionSystems::Work, Builder::show_work);
        cx.server(
            ProductionSystems::Search,
            UnitGrid::before_reading((Repairs::watch_idle, Repairs::search).chain()),
        );
    }
}

impl Production {
    /// Counts the units the match starts with, once they spawn, so what a unit may start is
    /// known before the first tick.
    pub fn start(world: &mut World) {
        Holdings::start(world);
    }

    /// The engine tag of a site, a building under construction: it blocks its attacks, casts and
    /// uses, so no action of its starts.
    pub const CONSTRUCTING: EngineTag = EngineTag::new(
        8,
        "constructing",
        TagProperties::NONE
            .with_block(Block::Attack)
            .with_block(Block::Cast)
            .with_block(Block::Use)
            .with_block(Block::Produce),
    );
    /// The engine tag of node types, which workers gather from.
    pub const NODE: EngineTag = EngineTag::new(9, "node", TagProperties::NONE);
    /// The engine tag of drop-off types, which workers take their loads to.
    pub const DROP_OFF: EngineTag = EngineTag::new(10, "drop_off", TagProperties::NONE);
    /// The engine tag of a worker in its gather loop, which another such worker passes through.
    pub const GATHERING: EngineTag =
        EngineTag::new(11, "gathering", TagProperties::NONE.with_passes());
    /// The engine tag of a site that grew in the tick, as a builder builds it.
    pub const BEING_BUILT: EngineTag = EngineTag::new(12, "being_built", TagProperties::NONE);
    /// The engine tag of a unit whose rebuild's site stands, which a filter selects only when it
    /// names it, so no action targets it, as `RebuildHoleBehavior` masks its hole while its
    /// building is rebuilt (04-capabilities/production.md, A hole rebuilds its building).
    pub const REBUILDING: EngineTag =
        EngineTag::new(13, "rebuilding", TagProperties::NONE.with_named_only());
    /// The engine tag of a rebuild's builder, which no player selects, as `RebuildHoleBehavior`
    /// makes its worker `OBJECT_STATUS_UNSELECTABLE` (04-capabilities/production.md, A hole
    /// rebuilds its building).
    pub const REBUILDER: EngineTag =
        EngineTag::new(14, "rebuilder", TagProperties::NONE.with_unselectable());

    /// Production's leave callback, for each of `entities` that is still in the match, in their
    /// order. By either cause the unit's owner gains what its train queue's entries paid, and the
    /// queue is empty (04-capabilities/production.md, A queue's money follows its producer out).
    /// One that leaves the match also lets its kept spawns fall, is lost to its spawner as a
    /// spawn that died with no killer, and frees the place it was made at: each does nothing a
    /// second time, so a unit that died first loses nothing twice.
    fn leave(world: &mut World, entities: &[Entity], cause: LeaveCause) {
        for &entity in entities {
            let Ok(mut unit) = world.get_entity_mut(entity) else {
                continue;
            };
            let queued =
                (unit.get::<TrainQueue>()).is_some_and(|queue| !queue.entries().is_empty());
            if !queued {
                continue;
            }
            let owner = unit.get::<Owner>().copied();
            let paid = unit.get_mut::<TrainQueue>().expect("its queue").take_paid();
            let resources = owner.and_then(|owner| world.player_resources_mut(owner.player_slot()));
            if let Some(mut resources) = resources {
                for paid in &paid {
                    resources.gain(paid.resource, paid.amount, GainKind::Refund);
                }
            }
        }
        if let LeaveCause::Owner(_) = cause {
            return;
        }
        let tick = *world.resource::<SimTick>();
        for &entity in entities {
            let Ok(unit) = world.get_entity(entity) else {
                continue;
            };
            let id = *unit.get::<StableId>().expect("a unit has an id");
            let spawn_of = unit.get::<SpawnOf>().copied();
            let made = unit.get::<MadeAt>().copied();
            KeptSpawns::fall(world, entity);
            if let Some(spawn_of) = spawn_of {
                KeptSpawns::lost(world, spawn_of.spawner(), id, tick.start(), None);
            }
            let Some(made) = made else {
                continue;
            };
            let (producer, place) = (made.producer(), made.place());
            let Some(producer) = world.entity_of(producer) else {
                continue;
            };
            // Read first, so a unit that died, whose place is free since, marks nothing changed.
            let held = world.get::<HeldPlaces>(producer);
            if held.is_none_or(|held| held.holder(place) != Some(id)) {
                continue;
            }
            let mut producer = world.entity_mut(producer);
            let (mut held, mut doors) = producer
                .get_components_mut::<(&mut HeldPlaces, Option<&mut Doors>)>()
                .expect("its places, and its doors apart from them");
            let mut places = ProducerPlaces {
                held: &mut held,
                doors: doors.as_deref_mut(),
            };
            places.release(place, id, tick.end());
        }
    }

    /// The checks of build and gather orders, each placement testing the units `S` sees.
    fn check_builds<S: TeamSight>() -> ScheduleConfigs<ScheduleSystem> {
        UnitGrid::before_reading(
            (Construction::check_builds::<S>, GatherLoop::check_gathers).chain(),
        )
    }

    /// The starts of the trains, the builds and the gathers, for the sight of `S`.
    fn start_builds<S: TeamSight>() -> ScheduleConfigs<ScheduleSystem> {
        (
            Trains::start_trains::<S>,
            Construction::forget_dead_builds,
            Construction::start_builds::<S>,
            GatherLoop::forget_dead_gathers,
            GatherLoop::run::<S>,
            GatherLoop::tag_gatherers,
            Repairs::forget_dead,
            Repairs::run,
            Docks::forget_dead,
            Docks::run,
        )
            .chain()
            .into_configs()
    }
}

#[cfg(feature = "internals")]
pub mod internals {
    use std::mem;

    use bevy_ecs::world::World;
    use campfire_actions::internals::TestAction;
    use campfire_actions::{
        ActionKind, ActionRange, ActionTarget, Actions, Aim, LoadedAction, ProgressDues,
    };
    use campfire_common::Ticks;
    use campfire_declarations::internals::BookLoad;
    use campfire_declarations::{ById, ByIdBuilder};
    use campfire_math::Num;
    use campfire_names::{Filter, Filters, MatchNames};
    use campfire_players::{ResourceAmount, ResourceBook};
    use campfire_sim::internals::SimWorldInternals;
    use campfire_sim::{IdAllocator, MatchRate, StableId};
    use campfire_stats::{ModifierBook, StatBook};
    use campfire_units::{BuildTarget, Life, StatId, UnitsWorld};
    use campfire_values::{ActionId, ModifierId, UnitType};

    use crate::Production;
    use crate::build_book::{BuildBook, NewBuild};
    use crate::builder::Builder;
    use crate::gather_spec::{GatherNames, GatherSpec};
    use crate::gatherer::{GatherStep, Gatherer};
    use crate::limit_book::LimitBook;
    use crate::mode_limits_data::LimitData;
    use crate::mode_power_data::PowerSpeedData;
    use crate::mode_supply_data::ModeSupplyData;
    use crate::power_book::{PowerBook, PowerRules};
    use crate::power_speed::PowerSpeed;
    use crate::queued_spec::QueuedSpec;
    use crate::research_data::ResearchHolder;
    use crate::research_spec::ResearchSpec;
    use crate::site::SiteProgress;
    use crate::supply_book::SupplyBook;
    use crate::supply_cost_book::SupplyCostBook;
    use crate::supply_data::SupplyData;
    use crate::train_spec::TrainSpec;
    use crate::type_limits::TypeLimits;

    /// A build tests add: its range in meters, its time, its cost in a player resource, and what
    /// it places, as its build book holds it.
    #[derive(Debug, Clone)]
    pub struct TestBuild<'a> {
        pub range: Num,
        pub time: Ticks,
        pub cooldown: Ticks,
        pub resource_cost: Option<ResourceAmount>,
        pub build: NewBuild<'a>,
    }

    impl Production {
        /// Adds a train of `unit_type` that takes `time` and costs `resource_cost`, no pool and no
        /// cooldown, to the match's action book and, in a match that runs production, its
        /// trains' book; in one that does not, it is an action of the train kind alone, which no
        /// pass trains.
        pub fn add_train(
            world: &mut World,
            unit_type: UnitType,
            time: Ticks,
            resource_cost: Option<ResourceAmount>,
        ) -> ActionId {
            let action = TestAction {
                resource_cost,
                ..TestAction::new(ActionKind::Train, Aim::None, ActionRange::Global, time)
            };
            let id = Actions::add(world, "train", action);
            if world.contains_resource::<ById<ActionId, QueuedSpec>>() {
                let spec = QueuedSpec::Train(TrainSpec {
                    unit_type,
                    at_place: false,
                });
                ById::<ActionId, QueuedSpec>::amend(world, |_, book| book.set(id, spec));
            }
            id
        }

        /// Adds a train of `unit_type` that takes `time`, as `add_train` adds one, that makes its
        /// unit at a free place of its producer.
        pub fn add_train_at_place(world: &mut World, unit_type: UnitType, time: Ticks) -> ActionId {
            let id = Self::add_train(world, unit_type, time, None);
            let spec = QueuedSpec::Train(TrainSpec {
                unit_type,
                at_place: true,
            });
            ById::<ActionId, QueuedSpec>::amend(world, |_, book| {
                let mut built = mem::take(book).reopen();
                built.take(id);
                built.set(id, spec);
                *book = built.build();
            });
            id
        }

        /// Adds a research of `modifier` for `holder` that takes `time` and costs
        /// `resource_cost`, no pool and no cooldown, to the match's action book and its
        /// researches' book, as `add_train` adds a train.
        pub fn add_research(
            world: &mut World,
            modifier: ModifierId,
            holder: ResearchHolder,
            time: Ticks,
            resource_cost: Option<ResourceAmount>,
        ) -> ActionId {
            let action = TestAction {
                resource_cost,
                ..TestAction::new(ActionKind::Research, Aim::None, ActionRange::Global, time)
            };
            let id = Actions::add(world, "research", action);
            let spec = QueuedSpec::Research(ResearchSpec { modifier, holder });
            ById::<ActionId, QueuedSpec>::amend(world, |_, book| book.set(id, spec));
            id
        }

        /// Resolves what `loaded`, which the action book of `world` loaded, trains, researches or
        /// gathers, into the match's books of each, as the load resolves it.
        pub fn load_action(world: &mut World, loaded: &LoadedAction<'_>) {
            let action = loaded.action;
            let modifiers = world.get_resource::<ModifierBook>();
            let names = world.resource::<MatchNames>();
            let unit_type = |scope, name: &str| names.named((scope, name));
            let queued = QueuedSpec::of(loaded, unit_type, modifiers).expect(
                "a test's train makes a type of its package, its research gives a modifier",
            );
            if let Some(spec) = queued {
                ById::<ActionId, QueuedSpec>::amend(world, |_, book| book.set(action, spec));
            }
            let names = GatherNames {
                resources: world.get_resource::<ResourceBook>(),
                stats: world.get_resource::<StatBook>(),
                tags: world.resource::<MatchNames>().tags(),
                rate: *world.resource::<MatchRate>(),
            };
            let gather = GatherSpec::of(loaded, names).expect("a test's gather resolves");
            if let Some(spec) = gather {
                ById::<ActionId, GatherSpec>::amend(world, |_, book| book.set(action, spec));
            }
        }

        /// Adds `build`, aimed at a point, no pool, to the match's action book and its build
        /// book.
        pub fn add_build(world: &mut World, build: TestBuild<'_>) -> ActionId {
            let action = TestAction {
                resource_cost: build.resource_cost,
                cooldown: build.cooldown,
                ..TestAction::new(
                    ActionKind::Build,
                    Aim::Point { clamp: false },
                    ActionRange::meters(build.range),
                    build.time,
                )
            };
            let id = Actions::add(world, "build", action);
            BuildBook::amend(world, |_, book| book.push(id, build.build));
            id
        }

        /// Adds a gather of `spec` from the nodes `aim` selects, within `range` meters, a trip of
        /// `time`, to the match's action book and its gathers' book.
        pub fn add_gather(
            world: &mut World,
            spec: GatherSpec,
            aim: Filter,
            range: Num,
            time: Ticks,
        ) -> ActionId {
            let action = TestAction::new(
                ActionKind::Gather,
                Aim::Unit {
                    filters: Filters::from([aim]),
                    trips: false,
                },
                ActionRange::meters(range),
                time,
            );
            let id = Actions::add(world, "gather", action);
            ById::<ActionId, GatherSpec>::amend(world, |_, book| book.set(id, spec));
            id
        }

        /// Counts supply, up to `max`, with each type's `supplies`, and the trains the book holds.
        pub fn count_supply(world: &mut World, max: u32, supplies: &[(UnitType, SupplyData)]) {
            let mut types = ByIdBuilder::default();
            for &(unit_type, supply) in supplies {
                types.set(unit_type, supply);
            }
            let costs = SupplyCostBook::new(
                types.build(),
                world.resource::<ById<ActionId, QueuedSpec>>(),
            );
            costs.load_into(world);
            (SupplyBook(Some(ModeSupplyData { max }))).load_into(world);
        }

        /// Limits each type of `types` by the key at its place among `keys`, as the mode's
        /// `[limits]` and the types' `limit` would, each option's at `picked`, and gives the
        /// match's entity its limits, as a mode's load gives them: of the trains and builds added
        /// before.
        pub fn limit(
            world: &mut World,
            keys: Vec<LimitData>,
            types: &[(UnitType, u8)],
            picked: u32,
        ) {
            let queued = world.resource::<ById<ActionId, QueuedSpec>>();
            let book = LimitBook::of(keys, types, queued, world.resource::<BuildBook>());
            let limits = TypeLimits::of(&book, |_| picked);
            book.load_into(world);
            let entity = world.match_entity().expect("a match whose players spawned");
            world.entity_mut(entity).insert(limits);
        }

        /// Slows production by `speed`, of a mode that counts power by the stat at `stat` and
        /// gives a short player no modifier, as its `[power]` would.
        pub fn slow_by_power(world: &mut World, stat: StatId, speed: &PowerSpeedData) {
            let speed = PowerSpeed::new(speed).expect("a test's speed keeps its rules");
            let rules = PowerRules {
                stat,
                short: None,
                speed: Some(speed),
            };
            PowerBook(Some(rules)).load_into(world);
        }

        /// The next stable id.
        pub fn allocate_id(world: &mut World) -> StableId {
            world.resource_mut::<IdAllocator>().allocate()
        }

        /// Orders `producer` to train what its slot 0 holds.
        pub fn order_train(world: &mut World, producer: StableId) {
            let entity = world.unit_entity(producer);
            ProgressDues::change(world, producer, entity, |progress, dues| {
                progress.order(0, ActionTarget::None, dues);
            })
            .expect("a producer has its progress");
        }

        /// The depot `id`'s life, and its progress while a site.
        pub fn site(world: &World, id: StableId) -> (Num, Option<Num>) {
            let life = world.part::<Life>(id).current();
            let progress = world
                .try_part::<SiteProgress>(id)
                .map(|progress| progress.get());
            (life, progress)
        }

        /// Where `builder`'s build order builds.
        pub fn order_of(world: &World, builder: StableId) -> Option<BuildTarget> {
            world
                .part::<Builder>(builder)
                .order()
                .map(|order| order.target)
        }

        /// The step of `worker`'s gather loop, none when it gathers nothing.
        pub fn gather_step(world: &World, worker: StableId) -> Option<GatherStep> {
            let gatherer = world.part::<Gatherer>(worker);
            gatherer.order().map(|order| order.step)
        }

        /// The node `worker`'s loop is at.
        pub fn node_of(world: &World, worker: StableId) -> Option<StableId> {
            let gatherer = world.part::<Gatherer>(worker);
            gatherer.order().map(|order| order.node.node)
        }
    }
}
