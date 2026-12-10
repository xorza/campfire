use campfire_names::Filter;
use campfire_values::TagSet;

use crate::armor::ArmorId;

/// The armors of a unit type, each a row of the book that holds it: the one its unit takes damage
/// through, and those it takes while its tags pass a test, the first that passes first
/// (04-capabilities/combat.md, Armor by tags).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeArmor {
    pub armor: Option<ArmorId>,
    pub armors: Box<[TaggedArmor]>,
}

/// An armor a unit takes damage through while its tags pass `when`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaggedArmor {
    pub when: Filter,
    pub armor: ArmorId,
}

impl TypeArmor {
    /// The armor a unit of `tags` takes damage through: the first of `armors` whose test its tags
    /// pass, else `armor`; none takes the whole.
    pub(crate) fn of(&self, tags: TagSet) -> Option<ArmorId> {
        let tagged = self
            .armors
            .iter()
            .find(|tagged| tagged.when.selects_tags(tags));
        tagged.map(|tagged| tagged.armor).or(self.armor)
    }
}
