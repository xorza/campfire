use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use campfire_common::DeclaredName;
use derive_more::Display;
use thiserror::Error;

use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;

/// The modifiers of the mode's data, by their names, each given by the stage that makes it, and
/// one of each name: a second of a name is refused where it is given (09-zero-hour.md, The
/// stages give a type's sections to one store).
#[derive(Debug, Default)]
pub(crate) struct ModeModifiers {
    by_name: BTreeMap<DeclaredName, Given>,
}

/// A modifier and what gave it.
#[derive(Debug)]
struct Given {
    from: ModifierSource,
    modifier: ImportedModifier,
}

/// What of the install a modifier of the mode is made of.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq)]
pub enum ModifierSource {
    #[display("a weapon's stage")]
    WeaponStage,
    #[display("an upgrade")]
    Upgrade,
    #[display("an upgrade's effect")]
    UpgradeEffect,
    #[display("a level")]
    Level,
    #[display("a science")]
    Science,
    #[display("a garrison")]
    Garrison,
    #[display("a hurt")]
    Hurt,
    #[display("a locomotor set")]
    DriveSet,
    #[display("a second life")]
    SecondLife,
    #[display("a propaganda tower")]
    Propaganda,
    #[display("a shortage of power")]
    Shortage,
    #[display("an overcharge")]
    Overcharge,
    #[display("a heal")]
    Heal,
    #[display("a horde")]
    Horde,
    #[display("a weapon's lock")]
    WeaponLock,
    #[display("a button's upgrade")]
    NeededUpgrade,
    #[display("a crate")]
    Crate,
    #[display("a poison")]
    Poison,
    #[display("a fire")]
    Fire,
    #[display("a designation")]
    Designation,
    #[display("a hack")]
    Hack,
    #[display("a drop zone")]
    DropZone,
    #[display("a cash bounty")]
    Bounty,
    #[display("a pilot's death")]
    Pilot,
    #[display("a car bomb")]
    CarBomb,
    #[display("a deploy")]
    Deploy,
    #[display("a hijack")]
    Hijack,
    #[display("a rider")]
    Rider,
    #[display("a battle plan")]
    BattlePlan,
    #[display("a power's area")]
    PowerArea,
    #[display("a spy")]
    Spy,
    #[display("a faction")]
    Faction,
    #[display("a map's script")]
    MapScript,
    #[display("a difficulty")]
    Difficulty,
}

/// Two modifiers of one name in the mode's one table, where each would replace the other: what
/// took the name first, and what was refused. An upgrade and a science of one name are legal in
/// the game.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{first} and {second} give one modifier, {name}")]
pub struct ModifierClash {
    pub name: DeclaredName,
    pub first: ModifierSource,
    pub second: ModifierSource,
}

impl ModeModifiers {
    /// Gives the mode `modifier` under `name`, of `from`. What one source gives alike again is
    /// the one modifier, as the modules of one trigger and one effect share theirs; another of
    /// the name is the import's error.
    pub(crate) fn insert(
        &mut self,
        from: ModifierSource,
        name: DeclaredName,
        modifier: ImportedModifier,
    ) -> Result<(), ModifierClash> {
        match self.by_name.entry(name) {
            Entry::Vacant(free) => {
                free.insert(Given { from, modifier });
                Ok(())
            }
            Entry::Occupied(held) if held.get().from == from && held.get().modifier == modifier => {
                Ok(())
            }
            Entry::Occupied(held) => Err(ModifierClash {
                name: held.key().clone(),
                first: held.get().from,
                second: from,
            }),
        }
    }

    /// Whether no stage gave any.
    pub(crate) fn is_empty(&self) -> bool {
        self.by_name.is_empty()
    }

    /// Each modifier, in the order of their names.
    pub(crate) fn iter(&self) -> impl ExactSizeIterator<Item = (&DeclaredName, &ImportedModifier)> {
        let given = self.by_name.iter();
        given.map(|(name, given)| (name, &given.modifier))
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use super::*;

    impl ModeModifiers {
        /// The modifier of `name`; a panic for a name it holds none of.
        pub(crate) fn of(&self, name: &str) -> &ImportedModifier {
            let held = self.iter().find(|(held, _)| held.as_str() == name);
            held.unwrap_or_else(|| panic!("no modifier {name}")).1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_holds_one_modifier_and_another_of_it_is_refused_with_both_sources() {
        let [fast, perk] = ["fast", "perk"].map(|name| DeclaredName::new(name).unwrap());
        let tagged = ImportedModifier::tagged(&fast);
        let mut modifiers = ModeModifiers::default();
        assert!(modifiers.is_empty());
        let (upgrade, science) = (ModifierSource::Upgrade, ModifierSource::Science);
        assert_eq!(
            modifiers.insert(upgrade, perk.clone(), tagged.clone()),
            Ok(())
        );
        // The same source's same modifier again is the one; its other modifier, and another
        // source's same one, are refused, and the first stays.
        assert_eq!(
            modifiers.insert(upgrade, perk.clone(), tagged.clone()),
            Ok(())
        );
        let clash = |second| ModifierClash {
            name: perk.clone(),
            first: upgrade,
            second,
        };
        let other = ImportedModifier::default();
        assert_eq!(
            modifiers.insert(upgrade, perk.clone(), other),
            Err(clash(upgrade))
        );
        let refused = modifiers.insert(science, perk.clone(), tagged.clone());
        assert_eq!(refused, Err(clash(science)));
        assert_eq!(
            clash(science).to_string(),
            "an upgrade and a science give one modifier, perk"
        );
        assert_eq!(
            modifiers.insert(science, fast.clone(), tagged.clone()),
            Ok(())
        );
        let held: Vec<_> = modifiers.iter().collect();
        assert_eq!(held, [(&fast, &tagged), (&perk, &tagged)]);
        assert!(!modifiers.is_empty());
        assert_eq!(modifiers.of("perk"), &tagged);
    }
}
