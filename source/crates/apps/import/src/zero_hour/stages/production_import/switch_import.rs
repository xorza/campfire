use std::collections::BTreeSet;
use std::mem;
use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_stats::UpgradeData;
use campfire_values::{FilterTag, TagFilterData};

use crate::zero_hour::error::NameError;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::loss::button_drop_cause::ButtonDropCause;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::stages::production_import::power_import::MadePower;
use crate::zero_hour::stages::production_import::switch_cast::SwitchCast;
use crate::zero_hour::stages::production_import::{
    ImportedAction, MadeSection, NamedButton, ProductionImport, action_message,
};
use crate::zero_hour::types::import_names::NamedObject;
use crate::zero_hour::types::weapon_switch::WeaponSwitch;

/// The switches production converts, each action made once, and what they give the mode as the
/// walk ends: the slots they lock, the tags of the upgrades they need, and those upgrades.
#[derive(Debug, Default)]
pub(crate) struct SwitchImport {
    /// The casts made, by their ids.
    made: BTreeSet<DeclaredName>,
    locks: BTreeSet<WeaponSlot>,
    held: BTreeSet<DeclaredName>,
    upgrades: BTreeSet<DeclaredName>,
}

impl SwitchImport {
    /// Converts the switch button `named` of the set of `producer` to a cast of it, made once for
    /// each producer and slot (09-zero-hour.md, A switch is an action): of the slot of its
    /// `WeaponSlot`, and, under `NEED_UPGRADE`, of a tag its producer holds while it or its player
    /// holds the upgrade, by an upgrade entry of its type (09-zero-hour.md, A switch needs its
    /// upgrade by a tag); its action, unless it drops the button.
    pub(super) fn switch<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
    ) -> Option<MadePower<'r>> {
        let (rules, button) = (cx.rules, named.button);
        let mut drop = |cause| {
            cx.stores.losses.drop(Dropped::of(named.name, cause));
            None
        };
        let switch = WeaponSwitch::of(producer.object, rules);
        let (Some(slot), Some(switch)) = (button.slot, switch) else {
            return drop(ButtonDropCause::NoSlot);
        };
        let kind = format!("switch_{}", slot.name().to_ascii_lowercase());
        let Ok(id) = producer.name.id(&kind) else {
            return drop(ButtonDropCause::LongName);
        };
        let needed = button.needed_upgrade().map(|upgrade| {
            let upgrade = ImportName::latin(upgrade);
            Ok::<_, NameError>((upgrade.declared()?, upgrade.suffixed("held")?))
        });
        let Ok(needed) = needed.transpose() else {
            return drop(ButtonDropCause::LongName);
        };
        let when = needed.map(|(upgrade, held)| {
            let entries = cx.stores.additions.type_mut(&producer.name).upgrades_mut();
            if !entries.iter().any(|entry| entry.modifier == held) {
                entries.push(UpgradeData {
                    triggers: vec![upgrade.clone()],
                    all: false,
                    sources: NonZeroU32::MIN,
                    conflicts: Vec::new(),
                    when: None,
                    modifier: held.clone(),
                });
            }
            self.upgrades.insert(upgrade);
            self.held.insert(held.clone());
            TagFilterData::new([FilterTag {
                name: held,
                negated: false,
            }])
        });
        self.locks.extend(switch.locked());
        let message = action_message(&id);
        let text = ProductionImport::text(&rules.strings, button, named.name);
        let action = self.made.insert(id.clone()).then(|| ImportedAction {
            keys: SwitchCast::keys(when, &message),
            made: MadeSection::Switch(SwitchCast::of(switch, slot, &rules.names)),
        });
        Some(MadePower {
            id,
            message,
            text,
            action,
            sciences: Vec::new(),
            unit: None,
        })
    }

    /// The modifiers its switches give, taken once: each slot's lock, of its tag, by `names`; each
    /// needed upgrade's tag, of its own name; and each upgrade they need, of nothing of its own.
    pub(super) fn take_modifiers(
        &mut self,
        names: &RulesNames,
    ) -> impl Iterator<Item = (ModifierSource, DeclaredName, ImportedModifier)> {
        let Self {
            locks,
            held,
            upgrades,
            ..
        } = mem::take(self);
        let locks = locks
            .into_iter()
            .map(|slot| names.weapon_lock(slot).clone());
        let tags = locks.chain(held).map(|tag| {
            let modifier = ImportedModifier::tagged(&tag);
            (ModifierSource::Switch, tag, modifier)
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
