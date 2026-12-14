use campfire_common::DeclaredName;
use campfire_values::{FilterData, FilterTag, RelationSet, TagFilterData};
use campfire_vision::SpyData;

use crate::zero_hour::format::ini::object_ini::object_kinds::{KindMask, ObjectKinds};
use crate::zero_hour::rules::rules_names::RulesNames;

/// The spies of a `SpyVisionUpdate` of `kinds`, held while its object holds `tag` and is not
/// disabled, as `onDisabledEdge` turns it off (04-capabilities/vision.md, A type may spy): one on
/// the hostile units of each kind, as `isAnyKindOf` takes a unit of any one, or one on every
/// hostile unit for every kind, as `doActivationWork` marks only the players its player regards
/// as `ENEMIES`, not the neutrals; none for a kind the import does not read or of no tag.
pub(crate) fn of(names: &RulesNames, kinds: KindMask, tag: &DeclaredName) -> Option<Vec<SpyData>> {
    let requires = TagFilterData::new([
        FilterTag {
            name: tag.clone(),
            negated: false,
        },
        FilterTag {
            name: names.disabled.clone(),
            negated: true,
        },
    ]);
    let spy = |tags| SpyData {
        on: FilterData {
            relations: RelationSet::Hostiles,
            tags,
        },
        requires: requires.clone(),
    };
    if kinds == KindMask::of(ObjectKinds::EVERY) {
        return Some(vec![spy(Vec::new())]);
    }
    let tags = names.mask_tags(kinds, false)?;
    Some(tags.into_iter().map(|tag| spy(vec![tag])).collect())
}
