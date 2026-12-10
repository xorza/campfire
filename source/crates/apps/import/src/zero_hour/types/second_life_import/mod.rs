use std::collections::{BTreeMap, BTreeSet};

use campfire_combat::SecondLifeData;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::Number;

use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::{ModeModifiers, ModifierClash, ModifierSource};
use crate::zero_hour::rules::rules_names::RulesNames;

/// The names of the modifiers of the types' second lives, one for each raise of their most life,
/// shared among the types of that raise, `second_life_<n>` from 1 in the raises' order, each
/// adding its raise to the life stat and giving the tag of a unit in its second life, which the
/// mode's modifiers hold (04-capabilities/combat.md, A type may live twice).
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct SecondLifeImport {
    names: BTreeMap<Num, DeclaredName>,
}

impl SecondLifeImport {
    /// The second lives of `raises`, those of the import's types that live twice, their
    /// modifiers, of `names`' life stat and second life's tag, given to `modifiers`; an error for
    /// a modifier's name another stage gave.
    pub(crate) fn of(
        raises: impl IntoIterator<Item = Num>,
        names: &RulesNames,
        modifiers: &mut ModeModifiers,
    ) -> Result<Self, ModifierClash> {
        let raises: BTreeSet<Num> = raises.into_iter().collect();
        let mut import = Self::default();
        for (at, raise) in (1..).zip(raises) {
            let name = DeclaredName::new(&format!("second_life_{at}"))
                .expect("a modifier's name the import gives");
            let life = ImportedModifier {
                tags: vec![names.second_life.clone()],
                ..ImportedModifier::adding([(names.life_stat.clone(), Number::from(raise))])
            };
            modifiers.insert(ModifierSource::SecondLife, name.clone(), life)?;
            import.names.insert(raise, name);
        }
        Ok(import)
    }

    /// The `second_life` of a type whose second life raises its most life by `raise`: its
    /// modifier, and `UNRESISTABLE` damage killing through it, as `UndeadBody::attemptDamage`
    /// passes it.
    pub(crate) fn data(&self, raise: Num) -> SecondLifeData {
        SecondLifeData {
            modifier: self.names[&raise].clone(),
            lethal: vec![DamageType::Unresistable.kind()],
        }
    }
}

#[cfg(test)]
mod tests;
