use std::collections::BTreeMap;
use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_stats::UpgradeData;
use campfire_values::{Number, Stat};

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::error::{NameError, NameSpace};
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::{
    HealthChange, IniUpgradeModule, UpgradeEffect,
};
use crate::zero_hour::looks::portable_structure;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::loss::upgrade_drop_cause::UpgradeDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::claimed_names::ClaimedNames;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::CombatImport;
use crate::zero_hour::stages::production_import::ProductionImport;
use crate::zero_hour::types::import_names::{NamedType, ProjectileNames};
use crate::zero_hour::types::stores::Stores;
use crate::zero_hour::types::upgrade_tag;

/// Zero Hour's upgrades (04-capabilities/production.md, An upgrade is a modifier;
/// 04-capabilities/stats.md, A unit type takes modifiers by upgrades; 09-zero-hour.md, Zero Hour's
/// upgrade flags are tags and stats). It gives the mode the modifier of each upgrade a research
/// gives or a module names, which gives nothing of its own, and the modifiers of the effects of
/// the types' modules, `[modifiers.<name>]`, each the tag of the set's `PLAYER_UPGRADE` it gives
/// or what it adds to stats, shared by the modules of one first trigger and one effect, but for
/// a second life of one type, which adds as the original's second module does; it gives each unit
/// type its `upgrades`, an entry of each of its object's modules that converts, as additions,
/// and writes the modules and the objects of sets it drops to the losses.
#[derive(Debug)]
pub(crate) struct UpgradeImport;

/// A module converted: its type's entry, the modifier of its effect, which the entry names, and
/// the upgrades its triggers and its conflicts name.
#[derive(Debug)]
struct ConvertedModule {
    entry: UpgradeData,
    effect: ImportedModifier,
    upgrades: Vec<DeclaredName>,
}

/// What the upgrades' conversion reads: the rules, the researches production converted, and the
/// weapons combat converted.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UpgradeSources<'a> {
    pub(crate) rules: &'a ZeroHourRules,
    pub(crate) production: &'a ProductionImport,
    pub(crate) combat: &'a CombatImport,
}

/// What a module's conversion reads: the rules, and the stats of the weapons' damage bonuses,
/// each with what a `WeaponBonusUpgrade` adds to it.
#[derive(Debug, Clone, Copy)]
struct ModuleSources<'a> {
    rules: &'a ZeroHourRules,
    bonuses: &'a BTreeMap<Stat, Number>,
}

impl UpgradeImport {
    /// Converts the upgrades of `sources`' rules: the modifier of each research of its
    /// production, and each module of the objects of the types of `names` that converts, of the
    /// damage bonuses of its combat's weapons, each type's entries given it in the additions of
    /// `stores` and each modifier in its modifiers. An error for two upgrades whose names give one
    /// modifier's, and for an effect's modifier of the name of an upgrade's or of a stage's of
    /// its combat, as one table holds them.
    pub(crate) fn convert(
        sources: UpgradeSources<'_>,
        names: &ProjectileNames<'_>,
        stores: &mut Stores,
    ) -> Result<(), ZeroHourError> {
        let UpgradeSources {
            rules,
            production,
            combat,
        } = sources;
        // An upgrade whose name passes the bytes a name holds is no error of the mode: each
        // module that names it drops.
        let mut upgrades = ClaimedNames::new(NameSpace::Upgrade);
        for upgrade in rules.upgrades.names() {
            if let Err(clash @ NameError::Clash(_)) = upgrades.claim(upgrade) {
                return Err(clash.into());
            }
        }
        let sources = ModuleSources {
            rules,
            bonuses: &combat.bonuses,
        };
        let upgrade = || (ModifierSource::Upgrade, ImportedModifier::default());
        for researched in production.actions.values() {
            if let Some(name) = researched.researched() {
                let (from, nothing) = upgrade();
                stores.modifiers.insert(from, name.clone(), nothing)?;
            }
        }
        for NamedType {
            name,
            object,
            imported,
        } in names.types()
        {
            let mut entries = Vec::new();
            // A heal is the heals' own stage's (09-zero-hour.md, The import converts every heal of
            // a unit).
            let modules = object.upgrades().iter();
            for module in
                modules.filter(|module| !matches!(module.effect, UpgradeEffect::AutoHeal(_)))
            {
                let converted = if imported.is_projectile() {
                    Err(UpgradeDropCause::Projectile)
                } else {
                    Self::module(sources, object, module, &entries)
                };
                match converted {
                    Ok(ConvertedModule {
                        entry,
                        effect,
                        upgrades,
                    }) => {
                        let effects = ModifierSource::UpgradeEffect;
                        (stores.modifiers).insert(effects, entry.modifier.clone(), effect)?;
                        for name in upgrades {
                            let (from, nothing) = upgrade();
                            stores.modifiers.insert(from, name, nothing)?;
                        }
                        entries.push(entry);
                    }
                    Err(cause) => stores.losses.drop(ImportLoss::UpgradeModule {
                        object: object.name.clone(),
                        class: module.class().to_owned(),
                        cause,
                    }),
                }
            }
            if !entries.is_empty() {
                stores
                    .additions
                    .type_mut(name)
                    .upgrades_mut()
                    .extend(entries);
            }
        }
        Ok(())
    }

    /// The entry of `module`, of `object`'s type of the entries `held` before it, with its
    /// trigger's and its conflicts' upgrades and its effect's modifier; why the import drops it. A
    /// conflict no file defines is no upgrade any player or object holds, so it keeps nothing from
    /// triggering, and goes. A radar of triggers its object grants itself as it is made holds from
    /// its spawn, of no trigger, and one not `DisableProof` conflicts with its player's shortage of
    /// power, as `Player::disableRadar` turns it off (09-zero-hour.md, The radar falls by an
    /// upgrade's conflict). A life its type holds an entry of already takes the next of `_2`, `_3`
    /// and so on after its name, as each `MaxHealthUpgrade` adds its own, where a tag or a weapon's
    /// bonus is a flag the original sets once however many modules set it.
    fn module(
        sources: ModuleSources<'_>,
        object: &IniObject,
        module: &IniUpgradeModule,
        held: &[UpgradeData],
    ) -> Result<ConvertedModule, UpgradeDropCause> {
        let ModuleSources { rules, bonuses } = sources;
        let modifier = |name: &str| {
            ImportName::latin(name)
                .declared()
                .map_err(|_| UpgradeDropCause::LongName)
        };
        let Some(first) = module.triggers.first() else {
            return Err(UpgradeDropCause::NoUpgrade);
        };
        if module
            .triggers
            .iter()
            .any(|name| rules.upgrades.get(name).is_none())
        {
            return Err(UpgradeDropCause::NoUpgrade);
        }
        let triggers = module
            .triggers
            .iter()
            .map(|name| modifier(name))
            .collect::<Result<Vec<_>, _>>()?;
        let conflicts = module.conflicts.iter();
        let conflicts = conflicts
            .filter(|name| rules.upgrades.get(name).is_some())
            .map(|name| modifier(name))
            .collect::<Result<Vec<_>, _>>()?;
        let names = &rules.names;
        let tag = || {
            let tag = upgrade_tag::of(module).map_err(|_| UpgradeDropCause::LongName)?;
            tag.ok_or(UpgradeDropCause::NoCondition)
        };
        let (suffix, effect) = match module.effect {
            UpgradeEffect::Armor => (
                "armor".to_owned(),
                ImportedModifier::tagged(&names.armor_upgrade),
            ),
            UpgradeEffect::WeaponSet => (
                "weapons".to_owned(),
                ImportedModifier::tagged(&names.weapon_upgrade),
            ),
            UpgradeEffect::WeaponBonus => (
                "bonus".to_owned(),
                ImportedModifier::adding(bonuses.clone()),
            ),
            UpgradeEffect::MaxHealth { add, change } => {
                if change != HealthChange::AddCurrentToo {
                    return Err(UpgradeDropCause::HealthChange);
                }
                if !(add > 0.0 && add.fract() == 0.0 && add < 1e9) {
                    return Err(UpgradeDropCause::BadNumber);
                }
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a whole number above 0 and below 10⁹"
                )]
                let add = add as u32;
                let life = (names.life_stat.clone(), Number::from(i64::from(add)));
                (format!("life_{add}"), ImportedModifier::adding([life]))
            }
            // The Control Rods add their object's `EnergyBonus` to its power, one modifier of each
            // bonus (09-zero-hour.md, The Control Rods give power).
            UpgradeEffect::PowerPlant => match object.energy_bonus() {
                0 => ("power".to_owned(), ImportedModifier::tagged(&tag()?)),
                bonus => {
                    let power = (names.power.clone(), Number::from(i64::from(bonus)));
                    let effect = ImportedModifier {
                        tags: vec![tag()?],
                        ..ImportedModifier::adding([power])
                    };
                    (format!("power_{bonus}"), effect)
                }
            },
            UpgradeEffect::Radar { .. } => {
                ("radar".to_owned(), ImportedModifier::tagged(&names.radar))
            }
            // A camouflage lets its object stealth (09-zero-hour.md, Camouflage is a tag).
            UpgradeEffect::Stealth => (
                "stealth".to_owned(),
                ImportedModifier::tagged(&names.can_stealth),
            ),
            UpgradeEffect::ModelCondition { .. } => {
                let tag = tag()?;
                (tag.as_str().to_owned(), ImportedModifier::tagged(&tag))
            }
            UpgradeEffect::SubObjects { .. } => {
                ("subobjects".to_owned(), ImportedModifier::tagged(&tag()?))
            }
            // An upgrade that swaps its object's command set gives the tag its look's panel of
            // that set tests (02-engine-core.md, An upgrade swaps a look's panel).
            UpgradeEffect::CommandSet { set: Some(_), .. } => {
                ("commandset".to_owned(), ImportedModifier::tagged(&tag()?))
            }
            // An upgrade that makes a portable structure inside its object gives it the
            // structure's part by its tag: a transport's entry opens, and a cannon's weapons arm
            // (04-capabilities/interaction.md, A bunker is an entry a tag opens;
            // 09-zero-hour.md, A portable structure is a part of its carrier).
            UpgradeEffect::ObjectCreation { .. }
                if portable_structure::structure(rules, module).is_some() =>
            {
                let tag =
                    portable_structure::tag(module).map_err(|_| UpgradeDropCause::LongName)?;
                let tag = tag.ok_or(UpgradeDropCause::NoCondition)?;
                ("created".to_owned(), ImportedModifier::tagged(&tag))
            }
            UpgradeEffect::PassengersFire => {
                let tag =
                    portable_structure::fire_tag(module).map_err(|_| UpgradeDropCause::LongName)?;
                let tag = tag.ok_or(UpgradeDropCause::NoCondition)?;
                ("fire".to_owned(), ImportedModifier::tagged(&tag))
            }
            UpgradeEffect::ObjectCreation { .. }
            | UpgradeEffect::CommandSet { set: None, .. }
            | UpgradeEffect::Other(_) => {
                return Err(UpgradeDropCause::Effect);
            }
            // Decoys draw while their tag holds (projectiles-that-can-be-shot.md, A type may
            // throw decoys).
            UpgradeEffect::Countermeasures(_) => {
                ("decoys".to_owned(), ImportedModifier::tagged(&tag()?))
            }
            UpgradeEffect::AutoHeal(_) => unreachable!("a heal is the heals' stage's"),
        };
        let adds = matches!(module.effect, UpgradeEffect::MaxHealth { .. });
        let mut name = ImportName::latin(first)
            .suffixed(&suffix)
            .map_err(|_| UpgradeDropCause::LongName)?;
        let base = name.clone();
        let mut next = 2_u32;
        while adds && held.iter().any(|entry| entry.modifier == name) {
            name = ImportName::of(base.as_str().as_bytes())
                .suffixed(&next.to_string())
                .map_err(|_| UpgradeDropCause::LongName)?;
            next += 1;
        }
        let upgrades = triggers.iter().chain(&conflicts).cloned().collect();
        let (triggers, all, conflicts) = match module.effect {
            UpgradeEffect::Radar { disable_proof } => {
                let short = (!disable_proof).then(|| names.underpowered.clone());
                let conflicts = conflicts.into_iter().chain(short).collect();
                if object.grants_itself(module) {
                    (Vec::new(), false, conflicts)
                } else {
                    (triggers, module.all, conflicts)
                }
            }
            _ => (triggers, module.all, conflicts),
        };
        Ok(ConvertedModule {
            entry: UpgradeData {
                triggers,
                all,
                sources: NonZeroU32::MIN,
                conflicts,
                when: None,
                modifier: name,
            },
            effect,
            upgrades,
        })
    }
}

#[cfg(test)]
mod tests;
