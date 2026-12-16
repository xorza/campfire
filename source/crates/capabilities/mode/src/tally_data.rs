use std::collections::BTreeSet;

use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_players::GainKind;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_values::{AnyOf, TagFilterData};
use serde::de::Error;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The mode's `[[tallies]]`: the counts of each player that the server keeps through a match and
/// its end shows, each with its weight in the player's score (04-capabilities/games.md, A player's tallies
/// are the mode's).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ModeTalliesData(pub Vec<TallyData>);

/// A tally: its name, what it counts, and the score each count is worth, none by default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TallyData {
    pub name: DeclaredName,
    pub counts: TallyCounts,
    pub score: u32,
}

/// What a tally counts: the units of a filter of tags its player made, lost or killed, or the
/// gains of a resource of the kinds it lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TallyCounts {
    Made(AnyOf<TagFilterData>),
    Lost(AnyOf<TagFilterData>),
    Killed(AnyOf<TagFilterData>),
    Earned(EarnedData),
}

/// A tally of gains: the resource, and the kinds of gain it counts, one at least.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EarnedData {
    pub resource: DeclaredName,
    pub from: BTreeSet<GainKind>,
}

/// As data writes it: its name, the one key of what it counts, and a score other than none.
impl Serialize for TallyData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("name", &self.name)?;
        match &self.counts {
            TallyCounts::Made(filter) => map.serialize_entry("made", filter)?,
            TallyCounts::Lost(filter) => map.serialize_entry("lost", filter)?,
            TallyCounts::Killed(filter) => map.serialize_entry("killed", filter)?,
            TallyCounts::Earned(earned) => map.serialize_entry("earned", earned)?,
        }
        if self.score != 0 {
            map.serialize_entry("score", &self.score)?;
        }
        map.end()
    }
}

/// A tally counts one thing, `made`, `lost`, `killed` or `earned`, and gains of one kind at least.
impl<'de> Deserialize<'de> for TallyData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            name: DeclaredName,
            made: Option<AnyOf<TagFilterData>>,
            lost: Option<AnyOf<TagFilterData>>,
            killed: Option<AnyOf<TagFilterData>>,
            earned: Option<EarnedData>,
            #[serde(default)]
            score: u32,
        }
        let Fields {
            name,
            made,
            lost,
            killed,
            earned,
            score,
        } = Fields::deserialize(deserializer)?;
        let counts = match (made, lost, killed, earned) {
            (Some(filter), None, None, None) => TallyCounts::Made(filter),
            (None, Some(filter), None, None) => TallyCounts::Lost(filter),
            (None, None, Some(filter), None) => TallyCounts::Killed(filter),
            (None, None, None, Some(earned)) => TallyCounts::Earned(earned),
            _ => {
                return Err(D::Error::custom(
                    "a tally counts one of made, lost, killed and earned",
                ));
            }
        };
        if let TallyCounts::Earned(earned) = &counts
            && earned.from.is_empty()
        {
            return Err(D::Error::custom("a tally of gains counts a kind at least"));
        }
        Ok(Self {
            name,
            counts,
            score,
        })
    }
}

impl DataSection for TallyData {
    const TABLE: DataTable = DataTable::new("A tally of the mode's `[[tallies]]`");
}

impl Section for ModeTalliesData {
    const TABLE: SectionTable = SectionTable::Mode;
    const KEY: &'static str = "tallies";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;
    use campfire_players::GainKind;

    use crate::tally_data::{ModeTalliesData, TallyCounts};

    #[derive(Debug, serde::Deserialize, serde::Serialize)]
    struct Holder {
        tallies: ModeTalliesData,
    }

    #[test]
    fn a_tally_counts_one_thing_and_writes_as_it_reads() {
        let text = r#"
[[tallies]]
name = "units_built"
made = ["all:infantry", "all:vehicle"]
score = 100

[[tallies]]
name = "units_lost"
lost = "all:infantry"

[[tallies]]
name = "earned"
earned = { resource = "money", from = ["income", "delivery"] }
"#;
        let read = Toml::parse::<Holder>(text).unwrap().tallies;
        let [made, lost, earned] = &*read.0 else {
            panic!("three tallies");
        };
        assert_eq!(made.score, 100);
        assert!(
            matches!(&made.counts, TallyCounts::Made(filters) if filters.as_slice().len() == 2)
        );
        assert_eq!(lost.score, 0);
        assert!(matches!(lost.counts, TallyCounts::Lost(_)));
        let TallyCounts::Earned(gains) = &earned.counts else {
            panic!("a tally of gains");
        };
        // The kinds read as a set, in their declared order: delivery before income.
        assert!(
            gains
                .from
                .iter()
                .eq(&[GainKind::Delivery, GainKind::Income])
        );
        let again = Toml::parse::<Holder>(&Toml::write(&Holder {
            tallies: read.clone(),
        }));
        assert_eq!(again.unwrap().tallies, read);
        let refused = |text: &str| {
            Toml::parse::<Holder>(text)
                .unwrap_err()
                .message()
                .to_owned()
        };
        assert_eq!(
            refused("[[tallies]]\nname = \"a\"\nmade = \"all\"\nlost = \"all\""),
            "a tally counts one of made, lost, killed and earned"
        );
        assert_eq!(
            refused("[[tallies]]\nname = \"a\""),
            "a tally counts one of made, lost, killed and earned"
        );
        assert_eq!(
            refused("[[tallies]]\nname = \"a\"\nearned = { resource = \"money\", from = [] }"),
            "a tally of gains counts a kind at least"
        );
    }
}
