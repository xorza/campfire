use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_math::{Distance, Num};
use campfire_script::{ApiVersion, Status};
use campfire_script::{DataSection, DataTable};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::shown_range_data::ShownRangeData;
use crate::sight::Sight;
use crate::spy_data::SpyData;
use crate::watch::Watch;

/// A unit type's `vision` section: how far it sees, in meters, how far it watches for enemies
/// (04-capabilities/vision.md, A unit watches to its own range), how far it detects when its tags
/// detect, its sight when it names none (04-capabilities/vision.md, A detector has its own range),
/// the tag of the hidden units it detects alone, every one when it names none
/// (04-capabilities/vision.md, A detector may detect mines alone), and how every other group sees
/// round it, when it is shown, and the units its team spies on (04-capabilities/vision.md, A type
/// may spy).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VisionData {
    #[serde(rename = "sight_range")]
    pub sight: Sight,
    #[serde(rename = "watch_range", skip_serializing_if = "Option::is_none")]
    pub watch: Option<Watch>,
    #[serde(rename = "detect_range", skip_serializing_if = "Option::is_none")]
    pub detect: Option<Distance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detects: Option<DeclaredName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<ShownRangeData>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spies: Vec<SpyData>,
}

/// A sight range that is not negative, or the section fails to read.
impl<'de> Deserialize<'de> for VisionData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            sight_range: Num,
            #[serde(default)]
            watch_range: Option<Num>,
            #[serde(default)]
            detect_range: Option<Distance>,
            #[serde(default)]
            detects: Option<DeclaredName>,
            #[serde(default)]
            shown: Option<ShownRangeData>,
            #[serde(default)]
            spies: Vec<SpyData>,
        }
        let fields = Fields::deserialize(deserializer)?;
        let sight = Sight::new(fields.sight_range)
            .ok_or_else(|| D::Error::custom("a sight range is a number that is not negative"))?;
        let watch = fields
            .watch_range
            .map(|range| {
                Watch::new(range).ok_or_else(|| {
                    D::Error::custom("a watch range is a number that is not negative")
                })
            })
            .transpose()?;
        Ok(Self {
            sight,
            watch,
            detect: fields.detect_range,
            detects: fields.detects,
            shown: fields.shown,
            spies: fields.spies,
        })
    }
}

impl DataSection for VisionData {
    const TABLE: DataTable = DataTable::new("A unit type's `vision`");
}

impl Section for VisionData {
    const TABLE: SectionTable = SectionTable::AnyType;
    const KEY: &'static str = "vision";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
