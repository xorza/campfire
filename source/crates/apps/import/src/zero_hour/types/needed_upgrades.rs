use std::collections::BTreeSet;
use std::mem;
use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_stats::UpgradeData;
use campfire_values::{FilterTag, TagFilterData};

use crate::zero_hour::error::NameError;
use crate::zero_hour::format::ini::command_button_ini::CommandButton;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::types::additions::Additions;

/// The upgrades the import's tests of a holder's upgrades name, as the buttons production converts
/// need under `NEED_UPGRADE` and a death weapon's triggers, and the tags their holders hold while
/// they or their players hold them (09-zero-hour.md, A button needs its upgrade by a tag), which
/// the mode takes as each stage ends: a stage that gives one again gives it alike.
#[derive(Debug, Default)]
pub(crate) struct NeededUpgrades {
    held: BTreeSet<DeclaredName>,
    upgrades: BTreeSet<DeclaredName>,
}

impl NeededUpgrades {
    /// The test of the tag `producer` holds while it or its player holds the upgrade `button`
    /// needs, as `held` gives it; none for a button that needs none. An error for a name past the
    /// most a name holds, which changes nothing.
    pub(crate) fn when(
        &mut self,
        additions: &mut Additions,
        producer: &TypeName,
        button: &CommandButton,
    ) -> Result<Option<TagFilterData>, NameError> {
        let Some(upgrade) = button.needed_upgrade() else {
            return Ok(None);
        };
        let held = self.held(additions, producer, upgrade)?;
        Ok(Some(TagFilterData::new([FilterTag {
            name: held,
            negated: false,
        }])))
    }

    /// The tag `holder` holds while it or its player holds the game's upgrade `upgrade`, given by
    /// an upgrade entry of its type in `additions`, once. An error for a name past the most a name
    /// holds, which changes nothing.
    pub(crate) fn held(
        &mut self,
        additions: &mut Additions,
        holder: &TypeName,
        upgrade: &str,
    ) -> Result<DeclaredName, NameError> {
        let upgrade = ImportName::latin(upgrade);
        let (upgrade, held) = (upgrade.declared()?, upgrade.suffixed("held")?);
        let entries = additions.type_mut(holder).upgrades_mut();
        if !entries.iter().any(|entry| entry.modifier == held) {
            entries.push(UpgradeData {
                triggers: vec![upgrade.clone()],
                all: false,
                sources: NonZeroU32::MIN,
                conflicts: Vec::new(),
                when: None,
                below: None,
                stays: false,
                modifier: held.clone(),
            });
        }
        self.upgrades.insert(upgrade);
        self.held.insert(held.clone());
        Ok(held)
    }

    /// The modifiers they give, taken once: each tag, of its own name, and each upgrade, of
    /// nothing of its own.
    pub(crate) fn take_modifiers(
        &mut self,
    ) -> impl Iterator<Item = (ModifierSource, DeclaredName, ImportedModifier)> {
        let Self { held, upgrades } = mem::take(self);
        let tags = held.into_iter().map(|tag| {
            let modifier = ImportedModifier::tagged(&tag);
            (ModifierSource::NeededUpgrade, tag, modifier)
        });
        let upgrades = upgrades.into_iter().map(|upgrade| {
            (
                ModifierSource::Upgrade,
                upgrade,
                ImportedModifier::default(),
            )
        });
        tags.chain(upgrades)
    }
}
