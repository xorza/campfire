use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::{FilterData, Stat};

use crate::zero_hour::error::NameError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::creation_list_ini::CreationNugget;
use crate::zero_hour::format::ini::object_ini::ini_auto_heal::IniAutoHeal;
use crate::zero_hour::format::ini::object_ini::ini_power::IniOclPower;
use crate::zero_hour::format::ini::object_ini::object_kinds::{KindMask, ObjectKind, ObjectKinds};
use crate::zero_hour::loss::button_drop_cause::ButtonDropCause;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::stages::production_import::overcharge_toggle::OverchargeToggle;
use crate::zero_hour::stages::production_import::power_cast::{PowerCast, PowerNames};
use crate::zero_hour::stages::production_import::{
    ImportedAction, MadeSection, NamedButton, ProductionImport, action_message,
};
use crate::zero_hour::types::area_write::AreaWrite;
use crate::zero_hour::types::import_names::NamedObject;

/// The special powers and the overcharges production converts, each action made once: what the
/// perks of the powers' sciences give for them, by the perks' names, the stats of their heals,
/// and the modifiers the overcharges hold while on, by their names, which the mode takes as the
/// walk ends.
#[derive(Debug, Default)]
pub(crate) struct PowerImport {
    pub(crate) modifiers: BTreeMap<DeclaredName, ImportedModifier>,
    pub(crate) stats: BTreeSet<Stat>,
    overcharges: BTreeMap<DeclaredName, ImportedModifier>,
    /// The module each power is made of, its first producer's, by the power's name.
    lists: BTreeMap<String, IniOclPower>,
    /// The overcharges' toggles made, by their ids.
    toggles: BTreeSet<DeclaredName>,
}

/// What a power's, an overcharge's or a switch's button made: its action's id, its message and its text, the
/// action the first time it is made, the sciences it needs, and the object its marker is, which
/// production visits as it does a trained unit.
#[derive(Debug)]
pub(super) struct MadePower<'r> {
    pub(super) id: DeclaredName,
    pub(super) message: String,
    pub(super) text: String,
    pub(super) action: Option<ImportedAction>,
    pub(super) sciences: Vec<String>,
    pub(super) unit: Option<NamedObject<'r>>,
}

impl PowerImport {
    /// Converts the special power button `named` of the set of `producer` to a
    /// cast of its producer, made once (09-zero-hour.md, A power is a cast of its building): of an
    /// `OCLSpecialPower` of its power made where its player aims, each of whose lists makes one
    /// object of a single-burst `AutoHealBehavior` of vehicles, the first list's object the area
    /// it lands, and of the power's science, whose perk's modifier gives the producer the cast's
    /// tag and the heal, each `UpgradeOCL` science's what its list heals past the one below; its
    /// action and the marker's object, which the cast's area is, unless it drops the button.
    pub(super) fn power<'r>(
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
        let power = button.power.as_deref();
        let held = power.and_then(|name| Some((name, rules.powers.named(name)?)));
        let Some((name, power)) = held else {
            return drop(PowerDropCause::NoPower);
        };
        let module = producer.object.powers().ocl.iter();
        let Some(module) = module
            .into_iter()
            .find(|module| module.power.as_deref() == Some(name))
        else {
            return drop(PowerDropCause::NoPower);
        };
        if !module.at_location {
            return drop(PowerDropCause::NotAtLocation);
        }
        // A power is one action, of its first producer's lists: a producer of other lists drops
        // its button, written down (09-zero-hour.md, A power is a cast of its building).
        if self.lists.get(name).is_some_and(|first| first != module) {
            return drop(PowerDropCause::OtherLists);
        }
        // The one object a list makes, of a single burst that starts on.
        let marker = |list: &str| {
            let nuggets = rules.creation_lists.lists().get(list)?;
            let [CreationNugget::Objects(creation)] = &**nuggets else {
                return None;
            };
            let [object] = &*creation.names else {
                return None;
            };
            let object = rules.objects.named(object)?;
            let (_, heal) = object.auto_heals().last()?;
            (creation.count == 1 && heal.single_burst && heal.starts_active)
                .then_some((object, heal))
        };
        let Some((object, first)) = module.list.as_deref().and_then(marker) else {
            return drop(PowerDropCause::NoBurst);
        };
        let upgrades = module
            .upgrades
            .iter()
            .map(|upgrade| marker(&upgrade.list).map(|(_, heal)| (upgrade.science.as_str(), heal)));
        let Some(upgrades) = upgrades.collect::<Option<Vec<_>>>() else {
            return drop(PowerDropCause::NoBurst);
        };
        let vehicle = KindMask::of(ObjectKinds::of(&[ObjectKind::Vehicle]));
        let vehicles = |heal: &IniAutoHeal| heal.kinds == vehicle;
        if !vehicles(first) || !upgrades.iter().all(|(_, heal)| vehicles(heal)) {
            return drop(PowerDropCause::Kind);
        }
        let Some(science) = power.science.as_deref() else {
            return drop(PowerDropCause::NoScience);
        };
        let perk = |science: &str| ImportName::latin(science).declared();
        let named = PowerNames::of(name).and_then(|names| {
            let first = perk(science)?;
            let upgrades = upgrades
                .iter()
                .map(|&(science, heal)| Ok((perk(science)?, heal)))
                .collect::<Result<Vec<_>, NameError>>()?;
            Ok((names, first, upgrades))
        });
        let Ok((power_names, first_perk, upgrades)) = named else {
            return drop(PowerDropCause::LongName);
        };
        let Ok(radius) = game_float::to_num(first.radius) else {
            return drop(PowerDropCause::NoBurst);
        };
        let Ok(typed) = cx.names.unit_type(object, rules) else {
            return drop(PowerDropCause::NoBurst);
        };
        let mut sciences = vec![science.to_owned()];
        sciences.extend(
            module
                .upgrades
                .iter()
                .map(|upgrade| upgrade.science.clone()),
        );
        let id = power_names.id.clone();
        let message = action_message(&id);
        let text = ProductionImport::text(&rules.strings, button, name);
        let area = typed.name.declared().clone();
        cx.stores.additions.type_mut(typed.name).area = Some(AreaWrite {
            radius,
            affects: FilterData::parse("allies:vehicle").expect("a filter the import gives"),
        });
        // A power is made once, of the first producer that holds its button: its cast, and with
        // it what its sciences' perks give for it.
        let made = self.lists.insert(name.to_owned(), module.clone()).is_none();
        let action = made.then(|| {
            power_names.give(&mut self.modifiers, (first_perk, first), &upgrades);
            self.stats.insert(power_names.heal.clone());
            ImportedAction {
                keys: PowerCast::keys(&power_names, power.reload_ms, &message),
                made: MadeSection::Cast(PowerCast::new(area)),
            }
        });
        Some(MadePower {
            id,
            message,
            text,
            action,
            sciences,
            unit: Some(NamedObject {
                name: typed.name.clone(),
                object: typed.object,
            }),
        })
    }

    /// Converts the overcharge button `named` of the set of `producer` to a toggle of it, made
    /// once for each producer (09-zero-hour.md, An overcharge is a toggle of its plant): of its
    /// `OverchargeBehavior`'s drain and floor, and the modifier of its `EnergyBonus`; its action,
    /// unless it drops the button.
    pub(super) fn overcharge<'r>(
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
        let Some(module) = producer.object.overcharge() else {
            return drop(ButtonDropCause::NoObject);
        };
        let share = |share: f32| {
            game_float::to_num(share)
                .ok()
                .filter(|&share| share >= Num::ZERO)
        };
        let (Some(drain), Some(floor)) = (share(module.drain), share(module.floor)) else {
            return drop(ButtonDropCause::BadNumber);
        };
        let Ok(id) = producer.name.id("overcharge") else {
            return drop(ButtonDropCause::LongName);
        };
        let bonus = producer.object.energy_bonus();
        let toggle = OverchargeToggle {
            drain,
            floor: (floor > Num::ZERO).then_some(floor),
            bonus: OverchargeToggle::bonus_name(bonus),
        };
        let modifier = OverchargeToggle::bonus_modifier(bonus, &rules.names.power);
        self.overcharges.insert(toggle.bonus.clone(), modifier);
        let message = action_message(&id);
        let text = ProductionImport::text(&rules.strings, button, named.name);
        let action = self.toggles.insert(id.clone()).then(|| ImportedAction {
            keys: toggle.keys(&rules.names.life, &message),
            made: MadeSection::Toggle,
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

    /// The modifiers its overcharges hold while on, by their names, taken once.
    pub(super) fn take_overcharges(&mut self) -> BTreeMap<DeclaredName, ImportedModifier> {
        mem::take(&mut self.overcharges)
    }
}
