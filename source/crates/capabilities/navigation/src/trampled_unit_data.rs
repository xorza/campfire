use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::de::{Error, Unexpected};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A unit type's `trampled = true`: each trampler walks through its static body
/// (04-capabilities/navigation.md, A type's static body may be trampled). A type of no trampling
/// leaves the key out, so `false` fails to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrampledUnitData;

impl Serialize for TrampledUnitData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(true)
    }
}

impl<'de> Deserialize<'de> for TrampledUnitData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if bool::deserialize(deserializer)? {
            Ok(Self)
        } else {
            let expected = "true: a type of no trampling leaves `trampled` out";
            Err(D::Error::invalid_value(Unexpected::Bool(false), &expected))
        }
    }
}

impl DataSection for TrampledUnitData {
    const TABLE: DataTable = DataTable::new("A unit type's `trampled`");
}

impl Section for TrampledUnitData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "trampled";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
