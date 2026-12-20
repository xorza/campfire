use std::collections::{BTreeMap, BTreeSet};

use campfire_common::DeclaredName;
use campfire_stats::HeldSources;
use campfire_values::{FilterData, Number, Stat};
use serde::{Serialize, Serializer};

/// A modifier as the mode's data writes it, `[modifiers.<name>]`: the fields of the engine's
/// modifier the import gives, each left out when empty, so one of none is an empty table, as an
/// upgrade's, which gives nothing of its own (09-zero-hour.md, One modifier type on the write
/// side).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct ImportedModifier {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) duration_ms: Option<Number>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) interval_ms: Option<Number>,
    /// The action its source runs at its carrier each interval.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) interval_action: Option<DeclaredName>,
    /// The action its carrier, or its source when it has one, runs at its carrier as it starts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_action: Option<DeclaredName>,
    /// The action its carrier, or its source when it has one, runs at its carrier as it runs out
    /// its time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) expire_action: Option<DeclaredName>,
    /// The units a player's modifier holds on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) affects: Option<FilterData>,
    /// The player modifier its carrier's player holds while a living carrier holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) player: Option<DeclaredName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) aura: Option<ImportedAura>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) held_sources: Option<HeldSources>,
    /// The params its stat changes read that the call that applies it gives.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub(crate) given: BTreeSet<DeclaredName>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) stats: BTreeMap<Stat, ImportedStat>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) tags: Vec<DeclaredName>,
}

/// A stat's change: an amount added, written bare, or a percent, `{ pct }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImportedStat {
    Add(Number),
    Pct(Number),
}

/// An aura as the mode's data writes it: its radius, the units it takes, whether its source is
/// spared, and the modifier it holds on them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ImportedAura {
    pub(crate) radius: Number,
    pub(crate) affects: FilterData,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) spares_source: bool,
    pub(crate) modifier: DeclaredName,
}

impl ImportedModifier {
    /// The modifier that gives the tag `tag`.
    pub(crate) fn tagged(tag: &DeclaredName) -> Self {
        Self {
            tags: vec![tag.clone()],
            ..Self::default()
        }
    }

    /// The modifier that adds to each stat of `stats` its amount.
    pub(crate) fn adding(stats: impl IntoIterator<Item = (Stat, Number)>) -> Self {
        let stats = stats.into_iter();
        Self {
            stats: stats.map(|(stat, by)| (stat, by.into())).collect(),
            ..Self::default()
        }
    }
}

impl From<Number> for ImportedStat {
    fn from(added: Number) -> Self {
        Self::Add(added)
    }
}

impl Serialize for ImportedStat {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Debug, Serialize)]
        struct Pct<'a> {
            pct: &'a Number,
        }
        match self {
            Self::Add(value) => value.serialize(serializer),
            Self::Pct(pct) => Pct { pct }.serialize(serializer),
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;
    use campfire_math::Num;
    use campfire_values::{ParamRef, Scalar};

    use super::*;

    #[test]
    fn a_modifier_writes_the_fields_it_holds_and_none_writes_an_empty_table() {
        assert_eq!(Toml::write(&ImportedModifier::default()), "");
        let tag = DeclaredName::new("veteran").unwrap();
        let tagged = ImportedModifier::tagged(&tag);
        assert_eq!(Toml::write(&tagged), "tags = [\"veteran\"]\n");
        // An amount is written bare, a percent as `{ pct }`.
        let [life, speed] = ["life", "speed"].map(|stat| Stat::named(stat).unwrap());
        let half = Number::Value(Scalar::Decimal(Num::HALF));
        let mut changed = ImportedModifier::adding([(life, Number::from(Num::int(50)))]);
        changed.stats.insert(speed, ImportedStat::Pct(half));
        assert_eq!(
            Toml::write(&changed),
            "[stats]\nlife = \"50\"\n\n[stats.speed]\npct = \"0.5\"\n"
        );
        assert!(changed.tags.is_empty());
        // The params its call gives, before its stats.
        let gain = DeclaredName::new("gain").unwrap();
        let given = ImportedModifier {
            given: BTreeSet::from([gain.clone()]),
            ..ImportedModifier::adding([(
                Stat::named("life").unwrap(),
                Number::Param(ParamRef { param: gain }),
            )])
        };
        assert_eq!(
            Toml::write(&given),
            "given = [\"gain\"]\n\n[stats.life]\nparam = \"gain\"\n"
        );
        assert_ne!(changed, tagged);
    }
}
