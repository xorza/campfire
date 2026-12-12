use bevy_ecs::resource::Resource;
use campfire_declarations::{Book, BookCx, BookError};
use campfire_names::{Filter, MatchNames, UnknownName};
use campfire_stats::ModifierBook;
use campfire_units::UnitTypes;
use campfire_values::{ModifierId, Named, PackageIndex, TagSet};

use crate::Combat;
use crate::error::CombatDataError;
use crate::mode_combat_data::ModeCombatData;

/// The mode's `[combat] target_modifiers`, each resolved, in their order
/// (projectiles-that-can-be-shot.md, An attacker may gain by its target's tags). Package data, not
/// state.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct TargetModifierBook(Vec<TargetModifier>);

/// A target modifier: an attacker whose target holds the tags `when` selects as it fires holds
/// `modifier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetModifier {
    pub when: Filter,
    pub modifier: ModifierId,
}

impl Book for TargetModifierBook {
    const SCRIPTS_ONLY: bool = false;

    fn share(&self, _: &mut MatchNames) {}
}

impl FromIterator<TargetModifier> for TargetModifierBook {
    /// The target modifiers in their order; at most `MOST`.
    fn from_iter<I: IntoIterator<Item = TargetModifier>>(iter: I) -> Self {
        let modifiers: Vec<_> = iter.into_iter().collect();
        assert!(
            modifiers.len() <= Self::MOST,
            "at most {} target modifiers",
            Self::MOST
        );
        Self(modifiers)
    }
}

impl TargetModifierBook {
    /// The most a mode lists, as a unit's gains hold a bit for each.
    pub const MOST: usize = 32;

    /// The mode's `[combat] target_modifiers`, each tag and modifier resolved; an error for more
    /// than `MOST`, or for a tag or a modifier the mode does not declare.
    pub(crate) fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let Some(data) = cx.mode_section::<ModeCombatData>() else {
            return Ok(Self::default());
        };
        let listed = &data.target_modifiers;
        if listed.is_empty() {
            return Ok(Self::default());
        }
        if listed.len() > Self::MOST {
            return Err(Combat::mode_error(CombatDataError::TargetModifiers));
        }
        let tags = cx.fact::<UnitTypes>()?.tags();
        let modifiers = cx.book::<ModifierBook>()?.names();
        listed
            .iter()
            .map(|target| {
                let when = Filter::resolve(target.when.filter(), tags).map_err(Combat::unknown)?;
                let name = target.modifier.as_str();
                let modifier = modifiers.named((PackageIndex::MODE, name)).ok_or_else(|| {
                    Combat::unknown(UnknownName::new(ModifierId::NAMES, &target.modifier))
                })?;
                Ok(TargetModifier { when, modifier })
            })
            .collect()
    }

    /// Whether it lists none, so no attacker gains by its target.
    pub(crate) const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many it lists.
    pub(crate) const fn len(&self) -> usize {
        self.0.len()
    }

    /// The places in its order of the target modifiers whose `when` selects `tags`.
    pub(crate) fn selecting(&self, tags: TagSet) -> impl Iterator<Item = usize> {
        let listed = self.0.iter().enumerate();
        listed
            .filter(move |(_, target)| target.when.selects_tags(tags))
            .map(|(at, _)| at)
    }

    /// The modifier at `at` in its order.
    pub(crate) fn modifier(&self, at: usize) -> ModifierId {
        self.0[at].modifier
    }
}
