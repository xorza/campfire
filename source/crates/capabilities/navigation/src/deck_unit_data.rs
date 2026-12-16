use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::de::{Error, Unexpected};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A unit type's `deck = true`: its box is a deck, flat at its body's height, while its unit lives
/// (04-capabilities/navigation.md, Two kinds of deck). A type of no deck leaves the key out, so
/// `false` fails to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeckUnitData;

impl Serialize for DeckUnitData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(true)
    }
}

impl<'de> Deserialize<'de> for DeckUnitData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if bool::deserialize(deserializer)? {
            Ok(Self)
        } else {
            let expected = "true: a type of no deck leaves `deck` out";
            Err(D::Error::invalid_value(Unexpected::Bool(false), &expected))
        }
    }
}

impl DataSection for DeckUnitData {
    const TABLE: DataTable = DataTable::new("A unit type's `deck`");
}

impl Section for DeckUnitData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "deck";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
