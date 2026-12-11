//! What the tests of the import's stages share.

use campfire_combat::BonusData;
use campfire_common::DeclaredName;

use crate::zero_hour::rules::rules_names::RulesNames;

/// `name`, a name a package declares.
pub(crate) fn declared(name: &str) -> DeclaredName {
    DeclaredName::new(name).unwrap()
}

/// A weapon's rate bonus of every weapon's stats, the veterancy's, the propaganda towers' and the
/// horde's.
pub(crate) fn every_rate() -> BonusData {
    let names = RulesNames::default();
    BonusData::of([
        names.veterancy_rate,
        names.propaganda_rate,
        names.horde_rate,
    ])
    .unwrap()
}
