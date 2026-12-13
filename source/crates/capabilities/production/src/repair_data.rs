use campfire_declarations::{Section, SectionTable};
use campfire_math::{Distance, Num};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_values::{FilterData, Share};
use serde::{Deserialize, Serialize};

use crate::error::ProductionDataError;

/// A unit type's `repair` section, which makes its units repair (04-capabilities/production.md,
/// Repair is a builder's own): what it heals a second, one of `share` and `amount`, the units it
/// repairs, those any of its filters selects by how its team regards theirs and their tags, how
/// near it comes to its target's body, from its own, and its search as it stands idle, none when
/// absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepairData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<Share>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<Num>,
    pub targets: Vec<FilterData>,
    pub reach: Distance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle: Option<RepairIdleData>,
}

/// What a repair heals a second: a share of its target's most life, as Zero Hour's dozer, or an
/// amount of life, as its Battle Drone (04-capabilities/production.md, A repair's rate is a share
/// or an amount).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepairRate {
    Share(Share),
    Amount(Num),
}

impl RepairRate {
    /// The life it heals a second of a target of `most` life.
    pub fn of(self, most: Num) -> Num {
        match self {
            Self::Share(share) => share.of_num(most),
            Self::Amount(amount) => amount,
        }
    }
}

impl RepairData {
    /// Its rate: its one of a share and an amount, an amount no less than none.
    pub(crate) fn rate(&self) -> Result<RepairRate, ProductionDataError> {
        match (self.share, self.amount) {
            (Some(share), None) => Ok(RepairRate::Share(share)),
            (None, Some(amount)) if amount >= Num::ZERO => Ok(RepairRate::Amount(amount)),
            (None, Some(_)) => Err(ProductionDataError::RepairHurts),
            (None, None) | (Some(_), Some(_)) => Err(ProductionDataError::RepairRates),
        }
    }
}

/// A repairer's search as it stands idle (04-capabilities/production.md, An idle builder repairs):
/// after `ms` milliseconds idle, the nearest hurt unit of its own player its repair takes within
/// `range` meters of it, between centers on the ground, and again each `ms` it finds none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepairIdleData {
    pub ms: u32,
    pub range: Distance,
}

impl DataSection for RepairData {
    const TABLE: DataTable = DataTable::new("A unit type's `repair`");
}

impl Section for RepairData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "repair";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
