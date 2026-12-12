use campfire_values::FilterData;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// What an action targets. In data: `none`, `point`, `direction`, or the filters of the units it
/// may target, a unit any of them selects: one filter, such as `enemies` or `enemies:avatar`, or a
/// list of two or more, such as `["enemies:air_target", "enemies:projectile"]`, as OpenRA's
/// `ValidTargets` lists the target types a weapon hits (projectiles-that-can-be-shot.md, What a
/// weapon may target is its targeting).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Targeting {
    None,
    Point,
    Direction,
    Unit(Vec<FilterData>),
}

/// As data writes it, the word, the filter or the list `Deserialize` reads.
impl Serialize for Targeting {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::None => serializer.serialize_str("none"),
            Self::Point => serializer.serialize_str("point"),
            Self::Direction => serializer.serialize_str("direction"),
            Self::Unit(filters) => match filters.as_slice() {
                [filter] => filter.serialize(serializer),
                several => several.serialize(serializer),
            },
        }
    }
}

impl<'de> Deserialize<'de> for Targeting {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// A word or a filter, or a list of filters.
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Written {
            One(String),
            Several(Vec<FilterData>),
        }
        match Written::deserialize(deserializer)? {
            Written::One(text) => match text.as_str() {
                "none" => Ok(Self::None),
                "point" => Ok(Self::Point),
                "direction" => Ok(Self::Direction),
                filter => FilterData::parse(filter)
                    .map(|filter| Self::Unit(vec![filter]))
                    .ok_or_else(|| Error::custom(format!("unknown targeting {filter:?}"))),
            },
            // One filter is written alone, so each targeting has one spelling.
            Written::Several(filters) if filters.len() >= 2 => Ok(Self::Unit(filters)),
            Written::Several(_) => Err(Error::custom(
                "a list of targeting holds two filters or more",
            )),
        }
    }
}
