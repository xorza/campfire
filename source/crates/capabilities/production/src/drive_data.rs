use campfire_declarations::{Section, SectionTable};
use campfire_math::Distance;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::{Deserialize, Serialize};

/// A unit type's `drive` section, which makes each unit of a `driven` type tied to one of its
/// units go where that unit is moved, though it walks not (04-capabilities/production.md, A tied
/// unit may be driven): straight to its maker's last move at `speed` meters a second, or at
/// `fast`'s after two moves within its window, as Zero Hour's `ParticleUplinkCannonUpdate` drives
/// its beam at its building's speeds; once its maker's tags block casting, its life ends within
/// `cut_ms`, if that is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriveData {
    pub speed: Distance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fast: Option<DriveFastData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut_ms: Option<u64>,
}

/// A drive's `fast`: the speed of a unit whose maker's last two moves came within `within_ms` of
/// each other, as a double click drives the Particle Cannon's beam at its fast speed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriveFastData {
    pub speed: Distance,
    pub within_ms: u64,
}

impl DataSection for DriveData {
    const TABLE: DataTable = DataTable::new("A unit type's `drive`");
}

impl Section for DriveData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "drive";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
