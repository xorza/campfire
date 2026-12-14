use std::collections::BTreeMap;

use campfire_codec::TomlValue;
use campfire_common::DeclaredName;
use campfire_values::{FilterTag, TagFilterData};
use serde::Serialize;

use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;

/// A level of a power: what it does, `then`, while its caster holds `tag`, the tag of the
/// level's science's perk, as `OCLSpecialPower::findOCL` takes the first `UpgradeOCL` whose
/// science its player has (09-zero-hour.md, A strike's level is the first case its caster's tags
/// hold).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PowerLevel<T> {
    pub(crate) tag: DeclaredName,
    pub(crate) then: T,
}

/// The listed `first` of a power's levels, `{ first = [ … ], to = "source" }`, which tests its
/// caster's tags.
#[derive(Debug, Serialize)]
struct First<'a> {
    first: Vec<Case<'a>>,
    to: &'static str,
}

/// A case of a power's levels: its list while its caster's tags pass `when`, or always for none.
#[derive(Debug, Serialize)]
struct Case<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    when: Option<TagFilterData>,
    then: &'a TomlValue,
}

impl<T> PowerLevel<T> {
    /// Has the perk of the level's science, among `perks`, the modifiers of the sciences' perks by
    /// the perks' names, give the level's tag, the perk's own name, as a science a crate tests
    /// gives it (09-zero-hour.md, A science a crate tests is a tag), once.
    pub(crate) fn grant(&self, perks: &mut BTreeMap<DeclaredName, ImportedModifier>) {
        let tags = &mut perks.entry(self.tag.clone()).or_default().tags;
        if !tags.contains(&self.tag) {
            tags.push(self.tag.clone());
        }
    }
}

/// The `on_resolve` of a power whose own list is `own` and whose levels' lists are `levels`, each
/// by its tag: `own` alone with no level, else the first case of the levels whose tag its caster
/// holds, then `own`.
pub(crate) fn on_resolve(own: &TomlValue, levels: &[(&DeclaredName, TomlValue)]) -> TomlValue {
    if levels.is_empty() {
        return own.clone();
    }
    let levels = levels.iter().map(|(tag, then)| Case {
        when: Some(TagFilterData::new([FilterTag {
            name: (*tag).clone(),
            negated: false,
        }])),
        then,
    });
    let own = Case {
        when: None,
        then: own,
    };
    let first = First {
        first: levels.chain([own]).collect(),
        to: "source",
    };
    TomlValue::of(&[first])
}
