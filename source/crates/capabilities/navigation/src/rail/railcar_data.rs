use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_math::Num;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_values::{FilterData, TagFilterData};
use serde::{Deserialize, Serialize};

/// A unit type's `railcar` section, which makes its units the engine or the cars of a map's rail
/// line (04-capabilities/navigation.md, A railcar's place is its distance along its rail): the
/// share of its speed one nothing pulls loses each tick, the speed, in meters a second, under
/// which one that slows stands, its engine, of a type that pulls, and what it strikes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RailcarData {
    pub friction: Num,
    pub rest_speed: Num,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine: Option<RailEngineData>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strikes: Vec<RailStrikeData>,
}

/// How an engine drives (04-capabilities/navigation.md, An engine stops at each stop of its rail):
/// its top speed, in meters a second; what it gains each tick, its acceleration, in meters a
/// second squared, and then its `growth`, a share of its speed; the speed it leaves a stop at; the
/// share of its speed it loses each tick it brakes; the milliseconds it waits at a stop, at least;
/// and the tags it holds as it leaves one, every time when absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RailEngineData {
    pub speed: Num,
    pub acceleration: Num,
    #[serde(default)]
    pub growth: Num,
    pub start_speed: Num,
    pub braking: Num,
    pub wait_ms: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaves: Option<TagFilterData>,
}

/// What a railcar strikes as it rolls at `speed` meters a second or more: the units any of its
/// filters selects, by how its team regards theirs and by their tags, each by the action of its
/// package, of the `crush` kind (04-capabilities/navigation.md, A railcar strikes what its body
/// meets).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RailStrikeData {
    pub units: Vec<FilterData>,
    #[serde(default)]
    pub speed: Num,
    pub action: DeclaredName,
}

impl DataSection for RailcarData {
    const TABLE: DataTable = DataTable::new("A unit type's `railcar`");
}

impl Section for RailcarData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "railcar";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
