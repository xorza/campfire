use campfire_declarations::{Section, SectionTable};
use campfire_math::Num;
use campfire_production::FramePoint;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_values::FilterData;
use serde::{Deserialize, Serialize};

/// A unit type's `airfield` section: for each of its production's places, in their order, the point
/// its unit waits at for its runway and the runway it takes; its runways, each from its start to
/// its end, every point in its own frame (04-capabilities/airfields.md, A jet takes off and lands
/// on its runway); its approach, where each runway's jets climb out to and land from
/// (04-capabilities/airfields.md, A jet takes off as a jet); the life a second it heals each unit
/// that rests at it, none for none (04-capabilities/airfields.md, A jet goes home); and the units
/// an order may dock at it to heal, by how its team regards theirs and their tags, none for none
/// (04-capabilities/airfields.md, A hurt aircraft lands at its airfield to heal). The section's
/// text: `AirfieldSpec` is the airfield a tick reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirfieldData {
    pub places: Vec<AirfieldPlace>,
    pub runways: Vec<RunwayData>,
    pub approach: ApproachData,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heal: Option<Num>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docks: Option<FilterData>,
}

/// An airfield's `approach`: its height in meters above a runway's end, and how far past the end
/// it lies, as a share of the runway's length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApproachData {
    pub height: Num,
    pub past: Num,
}

/// A place's point it waits at for its runway, and that runway's index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirfieldPlace {
    pub prep: FramePoint,
    pub runway: u8,
}

/// A runway, from the point a takeoff rolls from to the point it lifts at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunwayData {
    pub start: FramePoint,
    pub end: FramePoint,
}

impl DataSection for AirfieldData {
    const TABLE: DataTable = DataTable::new("A unit type's `airfield`");
}

impl Section for AirfieldData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "airfield";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
