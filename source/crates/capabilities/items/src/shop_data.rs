use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_math::Distance;
use campfire_script::{ApiVersion, Status};
use campfire_script::{DataSection, DataTable};
use campfire_values::{FilterData, Share};
use serde::Deserialize;

/// A unit type's `shop` section, which makes its units shops: the item types it sells, the player
/// resource it takes, how far from its body's edge it serves, the units it serves, and the share
/// of an item's cost a sale gives back, from 0 to 1.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopData {
    pub items: Vec<DeclaredName>,
    pub resource: DeclaredName,
    pub reach: Distance,
    pub buyers: FilterData,
    pub sell_share: Share,
}

impl DataSection for ShopData {
    const TABLE: DataTable = DataTable::new("A unit type's `shop`");
}

impl Section for ShopData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "shop";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
