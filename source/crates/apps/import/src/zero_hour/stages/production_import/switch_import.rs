use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use campfire_common::DeclaredName;

use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::loss::button_drop_cause::ButtonDropCause;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::stages::production_import::power_import::MadePower;
use crate::zero_hour::stages::production_import::switch_cast::SwitchCast;
use crate::zero_hour::stages::production_import::{
    ImportedAction, MadeSection, NamedButton, ProductionImport, action_message,
};
use crate::zero_hour::types::import_names::NamedObject;
use crate::zero_hour::types::needed_upgrades::NeededUpgrades;
use crate::zero_hour::types::weapon_switch::WeaponSwitch;

/// The switches production converts, each action made once, and what they give the mode as the
/// walk ends: the slots they lock.
#[derive(Debug, Default)]
pub(crate) struct SwitchImport {
    /// The casts made, by their ids.
    made: BTreeSet<DeclaredName>,
    locks: BTreeSet<WeaponSlot>,
}

impl SwitchImport {
    /// Converts the switch button `named` of the set of `producer` to a cast of it, made once for
    /// each producer and slot (09-zero-hour.md, A switch is an action): of the slot of its
    /// `WeaponSlot`, and, under `NEED_UPGRADE`, of the tag of `needed` its producer holds while
    /// it or its player holds the upgrade (09-zero-hour.md, A button needs its upgrade by a tag);
    /// its action, unless it drops the button.
    pub(super) fn switch<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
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
        let when = needed.when(&mut cx.stores.additions, &producer.name, button);
        let Ok(when) = when else {
            return drop(ButtonDropCause::LongName);
        };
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
            run_actions: BTreeMap::new(),
            sciences: Vec::new(),
            unit: None,
        })
    }

    /// The modifiers its switches give, taken once: each slot's lock, of its tag, by `names`.
    pub(super) fn take_modifiers(
        &mut self,
        names: &RulesNames,
    ) -> impl Iterator<Item = (ModifierSource, DeclaredName, ImportedModifier)> {
        let Self { locks, .. } = mem::take(self);
        locks.into_iter().map(|slot| {
            let tag = names.weapon_lock(slot).clone();
            let modifier = ImportedModifier::tagged(&tag);
            (ModifierSource::WeaponLock, tag, modifier)
        })
    }
}
