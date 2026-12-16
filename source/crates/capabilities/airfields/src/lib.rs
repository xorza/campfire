//! Airfields: the places and runways of the buildings that park units, and each parked unit's
//! sortie from its place into the air (04-capabilities/airfields.md, An airfield is a capability).

// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]

use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use campfire_declarations::{ById, Declarations, InstallCx, Module, ModuleSystems, SetPlace};
use campfire_navigation::FlightData;
use campfire_production::ProductionSystems;
use campfire_sim::{Capability, SimSystems};
use campfire_units::{AimOffset, AimOnly, BodyUnit, DriveSet, LeaveCallbacks, SpawnCallbacks};
use campfire_values::{Block, EngineTag, TagProperties, UnitType};

use crate::field_docks::FieldDocks;
use crate::run_entries::RunEntries;
use crate::run_flights::RunFlights;
use crate::run_orbits::RunOrbits;
use crate::sorties::Sorties;

mod airfield_data;
mod airfield_spec;
mod airfields_effect;
mod dive_data;
mod drop_action_data;
mod drops_data;
mod error;
mod field_dock;
mod field_docking;
mod field_docks;
mod formation_data;
mod home_at;
mod last_aim;
mod orbit_data;
mod run;
mod run_course;
mod run_dive;
mod run_drops;
mod run_edge;
mod run_effect_data;
mod run_end;
mod run_entries;
mod run_flights;
mod run_open_data;
mod run_orbit;
mod run_orbits;
mod runways;
mod sortie;
mod sortie_data;
mod sorties;

pub use crate::airfield_data::{AirfieldData, AirfieldPlace, ApproachData, RunwayData};
pub use crate::airfield_spec::{AirfieldSpec, RunwaySpec};
pub use crate::dive_data::{DiveData, StrafeData};
pub use crate::drop_action_data::DropActionData;
pub use crate::drops_data::DropsData;
pub use crate::error::{AirfieldDataError, RunError};
pub use crate::field_dock::FieldDock;
pub use crate::field_docking::FieldDocking;
pub use crate::formation_data::FormationData;
pub use crate::home_at::HomeAt;
pub use crate::last_aim::LastAim;
pub use crate::orbit_data::{OrbitData, OrbitFireData, SecondData};
pub use crate::run::Run;
pub use crate::run_edge::RunEdge;
pub use crate::run_effect_data::RunEffectData;
pub use crate::run_end::RunEnd;
pub use crate::run_open_data::RunOpenData;
pub use crate::runways::Runways;
pub use crate::sortie::Sortie;
pub use crate::sortie_data::{
    AimAlong, AimOffsetData, SortieData, SortieSpec, StrandedData, StrandedLoss,
};

/// The `airfields` capability: a building's places and runways, and the sorties of the units it
/// parks there; it needs production, whose places it reads, and navigation, which flies its
/// units (04-capabilities/airfields.md, An airfield is a capability).
#[derive(Debug)]
pub struct Airfields;

/// Airfields' steps.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AirfieldsSystems {
    /// Parked units go for their runways, taxi and roll, after the orders and trains start and
    /// before the units move.
    Sorties,
    /// The runs' aircraft leave past the bounds and enter as they come due, after the sorties.
    Runs,
}

impl ModuleSystems for AirfieldsSystems {
    const ALL: &'static [Self] = &[Self::Sorties, Self::Runs];

    fn place(self) -> SetPlace {
        match self {
            Self::Sorties => SetPlace::stage(SimSystems::Act).after(ProductionSystems::Start),
            Self::Runs => SetPlace::stage(SimSystems::Act).after(Self::Sorties),
        }
    }
}

impl Module for Airfields {
    const CAPABILITY: Option<Capability> = Some(Capability::Airfields);
    const NEEDS: &'static [Capability] = &[Capability::Production, Capability::Navigation];
    const USES: &'static [Capability] = &[
        Capability::Combat,
        Capability::Projectiles,
        Capability::Vision,
    ];
    type Systems = AirfieldsSystems;

    fn declare<D: Declarations>(d: &mut D) {
        d.section::<AirfieldData>();
        d.section::<SortieData>();
        d.engine_tags(&[
            Self::HELD,
            Self::AFTERBURNER,
            DriveSet::ATTACK,
            DriveSet::HOME,
        ]);
        d.book::<ById<UnitType, AirfieldSpec>>(AirfieldSpec::book);
        d.book::<ById<UnitType, SortieSpec>>(SortieSpec::book);
        d.component::<Runways>();
        d.component::<Sortie>();
        d.component::<LastAim>();
        d.component::<HomeAt>();
        d.component::<FieldDock>();
        d.component::<AimOffset>();
        d.component::<Run>();
        d.component::<AimOnly>();
        d.observer(RunOrbits::aimed);
        d.observer(FieldDocks::ordered);
        d.resource::<RunEntries>();
        d.listed::<RunEffectData>();
        d.listed::<DropActionData>();
        d.part::<BodyUnit, Runways>(|at| {
            at.of_type::<AirfieldSpec>()
                .map(|airfield| Runways::free_of(airfield.runways.len()))
        });
        d.part::<BodyUnit, Sortie>(|at| at.of_type::<SortieSpec>().map(|_| Sortie::FLYING));
        d.part::<BodyUnit, HomeAt>(|at| at.of_type::<SortieSpec>().map(|_| HomeAt::default()));
        d.part::<BodyUnit, FieldDock>(|at| at.of_type::<FlightData>().map(|_| FieldDock::NONE));
        d.part::<BodyUnit, LastAim>(|at| {
            at.of_type::<SortieSpec>()
                .filter(|spec| spec.attack_drive.is_some() || spec.aim_offset.is_some())
                .map(|_| LastAim::default())
        });
        d.part::<BodyUnit, AimOffset>(|at| {
            at.of_type::<SortieSpec>()
                .and_then(|spec| spec.aim_offset)
                .map(|_| AimOffset::NONE)
        });
        d.callback::<SpawnCallbacks>(Capability::Airfields, Sorties::park);
        d.callback::<LeaveCallbacks>(Capability::Airfields, Sorties::leave);
    }

    /// Adds airfields to a match: in Act, after the trains start and before the units move, the
    /// runways of the units that died go free, and each unit of a sortie steps its way from its
    /// place into the air and back, on the server and in a predicting client alike; then, on the
    /// server, the units an airfield held as it died or as its sale started die, and each airfield
    /// heals the units that rest at it while each stranded unit loses its life; then, on the
    /// server, the runs' aircraft that fly off past the bounds leave, those due enter, and each
    /// steps its delivery and drops, then its orbit.
    fn install(cx: &mut InstallCx<'_, Self::Systems>) {
        cx.add(
            AirfieldsSystems::Sorties,
            (Sorties::free_runways, FieldDocks::step, Sorties::step).chain(),
        );
        cx.server(
            AirfieldsSystems::Sorties,
            (Sorties::kill_held, Sorties::upkeep, Sorties::refill_decoys)
                .chain()
                .after(Sorties::step),
        );
        cx.server(
            AirfieldsSystems::Runs,
            (
                RunFlights::leave,
                RunFlights::enter,
                RunFlights::deliver,
                RunOrbits::orbit,
            )
                .chain(),
        );
    }
}

impl Airfields {
    /// The engine tag of a unit its airfield holds, from its runway's approach as it lands to its
    /// runway's end as it takes off: it blocks its walk and its attacks, so its orders wait for
    /// the air.
    pub const HELD: EngineTag = EngineTag::new(
        14,
        "airfield_held",
        TagProperties::NONE
            .with_block(Block::Move)
            .with_block(Block::Attack),
    );

    /// The engine tag of a unit whose afterburners its takeoff lights, from its pause at its
    /// runway's start to its climb past the runway's end (04-capabilities/airfields.md, A jet's
    /// exhaust and afterburners are tags).
    pub const AFTERBURNER: EngineTag = EngineTag::new(15, "afterburner", TagProperties::NONE);
}
