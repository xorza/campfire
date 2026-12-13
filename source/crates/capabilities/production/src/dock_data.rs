use std::num::NonZeroU32;

use campfire_declarations::{Section, SectionTable};
use campfire_math::Distance;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_values::FilterData;
use serde::{Deserialize, Serialize};

use crate::frame_point::FramePoint;

/// A unit type's `dock` section, which makes its units docks that mend
/// (04-capabilities/production.md, A dock mends one unit at a time): the units it takes, by how its
/// team regards theirs and their tags, the milliseconds over which it heals a docked unit the life
/// it missed as it docked, how near a unit comes to its point, and its point in its own frame, its
/// body when absent (04-capabilities/production.md, A dock has its point).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DockData {
    pub filter: FilterData,
    pub ms: NonZeroU32,
    pub reach: Distance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<FramePoint>,
}

impl DataSection for DockData {
    const TABLE: DataTable = DataTable::new("A unit type's `dock`");
}

impl Section for DockData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "dock";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
