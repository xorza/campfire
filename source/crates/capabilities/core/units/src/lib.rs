//! The units under every capability: their model, their books, their systems, their script
//! API, and the read of the script view.

// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]
#![expect(
    clippy::type_complexity,
    reason = "a Bevy query names its data and its filters in one type"
)]

mod bodies;
mod contracts;
mod error;
mod index;
mod kind;
mod map;
mod script;
mod scripts;
mod spawning;
mod state;
mod types;
mod unit_ticks;
mod units;
mod units_rules;
mod units_world;

pub use crate::bodies::accel_step::AccelStep;
pub use crate::bodies::body::Body;
pub use crate::bodies::body_form::BodyForm;
pub use crate::bodies::body_shape::BodyShape;
pub use crate::bodies::collision_data::{CollisionData, VariationData, VariationsData};
pub use crate::bodies::facing::{Facing, Turn};
pub use crate::bodies::move_step::MoveStep;
pub use crate::bodies::turn_step::TurnStep;
pub use crate::contracts::aim_offset::AimOffset;
pub use crate::contracts::arrived_short::ArrivedShort;
pub use crate::contracts::at_work::AtWork;
pub use crate::contracts::break_ticks::BreakTicks;
pub use crate::contracts::build_target::BuildTarget;
pub use crate::contracts::damage_hits::{DamageHit, DamageHits};
pub use crate::contracts::destination::{Destination, WalkGoal};
pub use crate::contracts::disguise::Disguise;
pub use crate::contracts::drive_set::DriveSet;
pub use crate::contracts::face_goals::FaceGoals;
pub use crate::contracts::firing_riders::FiringRiders;
pub use crate::contracts::flies_off::FliesOff;
pub use crate::contracts::flight_goal::FlightGoal;
pub use crate::contracts::forced_move::{Advanced, DashTo, ForcedMove, Goal};
pub use crate::contracts::forced_step::ForcedStep;
pub use crate::contracts::leave_callbacks::{LeaveCallbacks, LeaveCause};
pub use crate::contracts::leaving::Leaving;
pub use crate::contracts::level_raised::LevelRaised;
pub use crate::contracts::life::{Life, UnitLife, lives};
pub use crate::contracts::lifespan::Lifespan;
pub use crate::contracts::meter::Meter;
pub use crate::contracts::needed_level::NeededLevel;
pub use crate::contracts::on_wings::OnWings;
pub use crate::contracts::order_refs::{Ids, OrderRefs, RefMap, SerdeRefs};
pub use crate::contracts::orphaned::Orphaned;
pub use crate::contracts::pool_cost::PoolCost;
pub use crate::contracts::pool_id::PoolId;
pub use crate::contracts::pool_purse::{PoolPayer, PoolPurse};
pub use crate::contracts::remains::Remains;
pub use crate::contracts::rider_types::RiderTypes;
pub use crate::contracts::riders_called_out::RidersCalledOut;
pub use crate::contracts::seen_by::SeenBy;
pub use crate::contracts::spawn_level::SpawnLevel;
pub use crate::contracts::stat_id::StatId;
pub use crate::contracts::stealth_rider::StealthRider;
pub use crate::contracts::stuck::{Stick, Stuck};
pub use crate::contracts::teleported::Teleported;
pub use crate::contracts::tethered::{Tether, Tethered};
pub use crate::contracts::timed_death::TimedDeath;
pub use crate::contracts::track_levels::{TrackLevel, TrackLevels};
pub use crate::contracts::turn_pivot::TurnPivot;
pub use crate::contracts::unfinished::Unfinished;
pub use crate::contracts::unit_ordered::{OrderKind, UnitOrdered};
pub use crate::contracts::unit_sight::UnitSight;
pub use crate::contracts::walk::{Walk, WalkItem, WalkReadOnly, WalkReadOnlyItem};
pub use crate::contracts::walk_pace::{PacedWalk, WalkPace};
pub use crate::error::{
    GroundError, GroundLoadError, MapPointError, NegativeStep, PlayAreaError, TypesError,
    UnitTypeError,
};
pub use crate::index::deaths::{DeathRecord, DeathView, DeathViews, Deaths, Fallen};
pub use crate::index::died::Died;
pub use crate::index::due::Due;
pub use crate::index::host_traps::HostTraps;
pub use crate::index::living_spawns::LivingSpawns;
pub use crate::index::player_units::{Commanded, HeldPlayerUnits, PlayerUnits};
pub use crate::index::unit_grid::{GridBuild, GridUnits, UnitGrid, UnitsNear};
pub use crate::index::unit_tracker::{TrackedUnit, TrackedUnits, Tracking, UnitTracker};
pub use crate::kind::aim_only::AimOnly;
pub use crate::kind::avatar::Avatar;
pub use crate::kind::dead::Dead;
pub use crate::kind::entity_filters::{Acting, Casting, NotCasting, Sighted, UnitFilter};
pub use crate::kind::entity_kinds::EntityKinds;
pub use crate::kind::firing_rider::FiringRider;
pub use crate::kind::leader::Leader;
pub use crate::kind::owner::Owner;
pub use crate::kind::seeing_rider::SeeingRider;
pub use crate::kind::tie_driver::TieDriver;
pub use crate::kind::unit_entity::UnitEntity;
pub use crate::kind::unit_entity::body_unit::BodyUnit;
pub use crate::kind::unit_entity::delivery_entity::DeliveryEntity;
pub use crate::kind::working_rider::WorkingRider;
pub use crate::map::deck::{Deck, DeckProblem};
pub use crate::map::ground::{CellSplit, CoarseSpan, Ground};
pub use crate::map::ground_data::GroundData;
pub use crate::map::ground_point::GroundPoint;
pub use crate::map::height_grid::HeightGrid;
pub use crate::map::layer::Layer;
pub use crate::map::lowered_sample::LoweredSample;
pub use crate::map::lowered_samples::LoweredSamples;
pub use crate::map::map_book::{BoundsData, MapBook, MetricData, PlayData};
pub use crate::map::map_point::MapPoint;
pub use crate::map::map_region::MapRegion;
pub use crate::map::map_space::MapSpace;
pub use crate::map::match_decks::MatchDecks;
pub use crate::map::match_ground::MatchGround;
pub use crate::map::open_cell_run::{OpenCellAsk, OpenCellRun, OpenCellStand};
pub use crate::map::play_area::PlayArea;
pub use crate::map::region_book::RegionBook;
pub use crate::map::surface::{Surface, Surfaces};
pub use crate::map::wall::Wall;
pub use crate::map::wall_book::WallBook;
pub use crate::script::hit_handle::HitHandle;
pub use crate::script::script_book::ScriptBook;
pub use crate::script::units_call::UnitsCall;
pub use crate::script::view_reader::ViewReader;
pub use crate::scripts::{Scripts, ScriptsSystems};
pub use crate::spawning::cargoes::{Cargo, Cargoes};
pub use crate::spawning::spawn_at::SpawnAt;
pub use crate::spawning::spawn_callbacks::SpawnCallbacks;
pub use crate::spawning::spawn_of::SpawnOf;
pub use crate::spawning::spawn_point::SpawnPoint;
pub use crate::spawning::spawner::{SpawnBatch, Spawner};
pub use crate::spawning::type_lifespan::LifespanData;
pub use crate::spawning::variation::Variation;
pub use crate::spawning::variations::Variations;
pub use crate::state::unit_state::{
    AudienceAll, AudienceNone, AudienceOwner, AudienceTeam, StateAudience, UnitState,
};
pub use crate::state::unit_state_book::UnitStateBook;
pub use crate::types::declared_tags::DeclaredTags;
pub use crate::types::status_tags::StatusTags;
pub use crate::types::tag_book::TagBook;
pub use crate::types::tag_book::tag_effect::TagEffect;
pub use crate::types::tag_data::{ModeTagsData, TagData};
pub use crate::types::type_origin_book::{TypeOrigin, TypeOriginBook};
pub use crate::types::unit_steps::UnitSteps;
pub use crate::types::unit_type_book::UnitTypeBook;
pub use crate::types::unit_type_core::{TypeParamsData, TypeTagsData, UnitTypeCore};
pub use crate::types::unit_types::{UnitTypeBooks, UnitTypes};
pub use crate::units::{Units, UnitsSystems};
pub use crate::units_world::UnitsWorld;

#[cfg(feature = "internals")]
pub mod internals {
    pub use crate::spawning::spawn::Spawn;
    pub use crate::units::internals::TEST_PACKAGE;
    #[expect(
        clippy::module_name_repetitions,
        reason = "a module's world trait for tests and benches is `<Module>WorldInternals` (AGENTS.md)"
    )]
    pub use crate::units_world::internals::UnitsWorldInternals;
}
