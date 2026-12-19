use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, Status};
use campfire_units::MapPoint;
use serde::{Deserialize, Serialize};

/// A map's `[[rails]]`, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MapRailsData(pub Vec<RailLineData>);

/// A rail line of the map (04-capabilities/navigation.md, A rail line is no path): its points from
/// its start, two at the least, whether the last leads on to the first, and the places among its
/// points, from 0, of its stops, where an engine brakes, and of its covered points, from each of
/// which to the next its cars are unseen, as in a tunnel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RailLineData {
    pub points: Vec<MapPoint>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub covered: Vec<u32>,
}

impl Section for MapRailsData {
    const TABLE: SectionTable = SectionTable::Map;
    const KEY: &'static str = "rails";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
