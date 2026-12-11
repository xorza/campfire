use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_stats::{HeldSources, UpgradeData, UpgradesData};
use campfire_values::Number;

use crate::zero_hour::error::{NameError, ZeroHourError};
use crate::zero_hour::format::error::FloatError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_propaganda::IniPropaganda;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::IniUpgradeModule;
use crate::zero_hour::looks::portable_structure;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::upgrade_drop_cause::UpgradeDropCause;
use crate::zero_hour::modifiers::imported_modifier::{ImportedAura, ImportedModifier};
use crate::zero_hour::modifiers::mode_modifiers::{ModifierClash, ModifierSource};
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::additions::Additions;
use crate::zero_hour::types::import_names::{NamedType, ProjectileNames};
use crate::zero_hour::types::stores::Stores;

/// Zero Hour's propaganda towers as auras (09-zero-hour.md, A propaganda tower is an aura). It
/// gives each type of a `PropagandaTowerBehavior` of its own or whose upgrade makes a portable
/// tower inside it the entries of its tower's upgrades, after its own, as additions; gives the
/// mode the upgrades those entries name and the modifiers of the auras and of their heals,
/// `[modifiers.<name>]`: an aura's, which holds its heal on the allied units within its radius,
/// or a heal's, of what it adds to the share of life regained and to the rate of fire, held from
/// one tower at a time; and writes the towers it drops, by their object's name, to the losses.
#[derive(Debug)]
pub(crate) struct PropagandaImport;

/// What the game data adds to the rate of fire of a unit a tower heals, and of one an upgraded
/// tower heals: `ENTHUSIASTIC`'s and `SUBLIMINAL`'s bonus less 1.
#[derive(Debug, Clone)]
struct TowerRates {
    heal: Number,
    upgraded: Number,
}

/// A tower's modifiers, by their names: its aura, its heal, its upgraded aura and its upgraded
/// heal.
type TowerModifiers = [(DeclaredName, ImportedModifier); 4];

/// A tower the import converts: its object's name in the game, its module, and its modifiers'
/// names.
#[derive(Debug, Clone, Copy)]
struct Tower<'a> {
    object: &'a str,
    tower: &'a IniPropaganda,
    names: &'a TowerNames,
}

/// The names of a tower's modifiers: its aura's and its heal's, and those of its upgraded heal.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TowerNames {
    aura: DeclaredName,
    heal: DeclaredName,
    upgraded: DeclaredName,
    upgraded_heal: DeclaredName,
}

impl PropagandaImport {
    /// Converts the towers of the types of `names`, the objects of `rules`: a type's own, as the
    /// Speaker Tower's, an upgrade of no trigger, and its upgraded heal one of its
    /// `UpgradeRequired`, both while the unit is no site, as `PropagandaTowerBehavior::update`
    /// skips a tower under construction; a portable tower's, as the Overlord's, an upgrade of the
    /// triggers of the module that makes it, and its upgraded heal one of those and its
    /// `UpgradeRequired`, both of the module's conflicts. An error for a name past the bytes a
    /// declared name holds, a number of the game data of no `Num`, or a modifier's name another
    /// stage gave.
    pub(crate) fn convert(
        rules: &ZeroHourRules,
        names: &ProjectileNames<'_>,
        stores: &mut Stores,
    ) -> Result<(), ZeroHourError> {
        let game = &rules.game_data;
        let rate = |rate: f32| {
            game_float::to_num(rate - 1.0)
                .map(Number::from)
                .map_err(|_| ZeroHourError::Propaganda)
        };
        let rates = TowerRates {
            heal: rate(game.enthusiastic_rate)?,
            upgraded: rate(game.subliminal_rate)?,
        };
        for NamedType { name, object, .. } in names.types() {
            if let Some(tower) = object.propaganda() {
                let names = TowerNames::of(name.declared())?;
                let made = Tower {
                    object: &object.name,
                    tower,
                    names: &names,
                };
                if let Some(modifiers) = Self::modifiers(made, &rates, rules, &mut stores.losses) {
                    let built = |triggers, modifier: &DeclaredName| UpgradeData {
                        triggers,
                        all: false,
                        sources: NonZeroU32::MIN,
                        conflicts: Vec::new(),
                        when: Some(rules.names.built.clone()),
                        modifier: modifier.clone(),
                    };
                    let mut entries = vec![built(Vec::new(), &names.aura)];
                    if let Some(required) = &tower.upgrade {
                        let required = ImportName::latin(required).declared()?;
                        entries.push(built(vec![required], &names.upgraded));
                    }
                    Self::give((name, entries), modifiers, stores)?;
                }
            }
            for module in object.upgrades() {
                let Some(structure) = portable_structure::structure(rules, module) else {
                    continue;
                };
                let Some(tower) = structure.propaganda() else {
                    continue;
                };
                let declared = ImportName::latin(&structure.name).declared()?;
                let names = TowerNames::of(&declared)?;
                let made = Tower {
                    object: &structure.name,
                    tower,
                    names: &names,
                };
                if let Some(modifiers) = Self::modifiers(made, &rates, rules, &mut stores.losses) {
                    let entries = Self::carried(module, tower, &names)?;
                    Self::give((name, entries), modifiers, stores)?;
                }
            }
        }
        Ok(())
    }

    /// The modifiers of `made`, as `tower` makes them; none for a tower whose own number the
    /// engine cannot hold, which drops the tower alone, written to `losses` (09-zero-hour.md, A
    /// fault of one object drops its part).
    fn modifiers(
        made: Tower<'_>,
        rates: &TowerRates,
        rules: &ZeroHourRules,
        losses: &mut LossLog,
    ) -> Option<TowerModifiers> {
        let modifiers = Self::tower(made.tower, made.names, rates, rules);
        if modifiers.is_err() {
            losses.drop(Dropped::of(made.object, UpgradeDropCause::BadNumber));
        }
        modifiers.ok()
    }

    /// Gives the type of `name` the entries `entries` of a tower, after those it holds, and the
    /// mode the upgrades they name and the tower's modifiers `modifiers`.
    fn give(
        (name, entries): (&TypeName, Vec<UpgradeData>),
        modifiers: TowerModifiers,
        stores: &mut Stores,
    ) -> Result<(), ModifierClash> {
        for entry in &entries {
            for upgrade in entry.triggers.iter().chain(&entry.conflicts) {
                let nothing = ImportedModifier::default();
                (stores.modifiers).insert(ModifierSource::Upgrade, upgrade.clone(), nothing)?;
            }
        }
        Self::entries(&mut stores.additions, name).extend(entries);
        for (name, modifier) in modifiers {
            (stores.modifiers).insert(ModifierSource::Propaganda, name, modifier)?;
        }
        Ok(())
    }

    /// The entries of the upgrades of the type of `name` in `additions`, after those it holds.
    fn entries<'a>(additions: &'a mut Additions, name: &TypeName) -> &'a mut Vec<UpgradeData> {
        let upgrades = &mut additions.type_mut(name).upgrades;
        &mut upgrades.get_or_insert_with(|| UpgradesData(Vec::new())).0
    }

    /// The entries of the upgrades of a carrier whose module `module` makes the portable tower
    /// `tower`, of `names`: its aura by the module's triggers, and its upgraded heal by those and
    /// its `UpgradeRequired`, both of the module's conflicts.
    fn carried(
        module: &IniUpgradeModule,
        tower: &IniPropaganda,
        names: &TowerNames,
    ) -> Result<Vec<UpgradeData>, NameError> {
        let named = |names: &[String]| -> Result<Vec<DeclaredName>, NameError> {
            names
                .iter()
                .map(|name| ImportName::latin(name).declared())
                .collect()
        };
        let triggers = named(&module.triggers)?;
        let conflicts = named(&module.conflicts)?;
        let mut entries = vec![UpgradeData {
            triggers: triggers.clone(),
            all: module.all,
            sources: NonZeroU32::MIN,
            conflicts: conflicts.clone(),
            when: None,
            modifier: names.aura.clone(),
        }];
        if let Some(required) = &tower.upgrade {
            let required = ImportName::latin(required).declared()?;
            entries.push(UpgradeData {
                triggers: triggers.into_iter().chain([required]).collect(),
                all: true,
                sources: NonZeroU32::MIN,
                conflicts,
                when: None,
                modifier: names.upgraded.clone(),
            });
        }
        Ok(entries)
    }

    /// The modifiers of `tower`, of `names`: its aura and its upgraded aura, each of its radius on
    /// the allied units but structures, and their heals, the upgraded one of what its heal adds
    /// past the base, each with its rate of fire of `rates`, as `WeaponBonus::appendBonuses` adds
    /// a bonus; an error for a number of the tower's that no `Num` holds.
    fn tower(
        tower: &IniPropaganda,
        names: &TowerNames,
        rates: &TowerRates,
        rules: &ZeroHourRules,
    ) -> Result<TowerModifiers, FloatError> {
        let rules = &rules.names;
        let num = |value: f32| game_float::to_num(value).map(Number::from);
        let radius = num(tower.radius)?;
        let aura = |modifier: &DeclaredName| ImportedModifier {
            aura: Some(ImportedAura {
                radius: radius.clone(),
                affects: rules.allied_units.clone(),
                spares_source: false,
                modifier: modifier.clone(),
            }),
            ..ImportedModifier::default()
        };
        let heal = |share: f32, rate: &Number| -> Result<ImportedModifier, FloatError> {
            Ok(ImportedModifier {
                held_sources: Some(HeldSources::One),
                ..ImportedModifier::adding([
                    (rules.life_regen_share.clone(), num(share)?),
                    (rules.propaganda_rate.clone(), rate.clone()),
                ])
            })
        };
        Ok([
            (names.aura.clone(), aura(&names.heal)),
            (names.heal.clone(), heal(tower.heal, &rates.heal)?),
            (names.upgraded.clone(), aura(&names.upgraded_heal)),
            (
                names.upgraded_heal.clone(),
                heal(tower.upgraded_heal - tower.heal, &rates.upgraded)?,
            ),
        ])
    }
}

impl TowerNames {
    /// The names of the modifiers of the tower `tower`, a type's or a portable structure's.
    fn of(tower: &DeclaredName) -> Result<Self, NameError> {
        let name = |suffix: &str| ImportName::of(tower.as_str().as_bytes()).suffixed(suffix);
        Ok(Self {
            aura: name("propaganda")?,
            heal: name("propaganda_heal")?,
            upgraded: name("propaganda_upgraded")?,
            upgraded_heal: name("propaganda_upgraded_heal")?,
        })
    }
}

#[cfg(test)]
mod tests;
