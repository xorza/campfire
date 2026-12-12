use bevy_ecs::resource::Resource;
use campfire_declarations::{Book, BookCx, BookError};
use campfire_names::{MatchNames, UnknownName};
use campfire_stats::ModifierBook;
use campfire_values::{ModifierId, Named};

use crate::Combat;
use crate::attack_effect_data::AttackEffectData;

/// The modifiers the packages' `attack` effects hold while the targets they give last, each once,
/// in their order (04-capabilities/combat.md, An ability may give its unit a target). Package
/// data, not state.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct AbilityTargetBook(Vec<ModifierId>);

impl Book for AbilityTargetBook {
    const SCRIPTS_ONLY: bool = false;

    fn share(&self, _: &mut MatchNames) {}
}

impl FromIterator<ModifierId> for AbilityTargetBook {
    fn from_iter<I: IntoIterator<Item = ModifierId>>(iter: I) -> Self {
        let mut modifiers: Vec<_> = iter.into_iter().collect();
        modifiers.sort_unstable();
        modifiers.dedup();
        Self(modifiers)
    }
}

impl AbilityTargetBook {
    /// The modifiers of every package's `attack` effects, each resolved in its package.
    pub(crate) fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let listed: Vec<_> = AttackEffectData::listed(cx).collect();
        if listed.is_empty() {
            return Ok(Self::default());
        }
        let modifiers = cx.book::<ModifierBook>()?.names();
        listed
            .into_iter()
            .map(|(package, attack)| {
                let name = attack.modifier.as_str();
                modifiers.named((package, name)).ok_or_else(|| {
                    Combat::unknown(UnknownName::new(ModifierId::NAMES, &attack.modifier))
                })
            })
            .collect()
    }

    /// Whether no effect gives a target, so no unit holds a modifier by one.
    pub(crate) const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
