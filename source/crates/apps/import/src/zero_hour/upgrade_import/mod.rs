use std::collections::{BTreeMap, BTreeSet};

use campfire_codec::TomlValue;
use campfire_common::DeclaredName;
use campfire_stats::{UpgradeData, UpgradesData};
use campfire_values::{Number, Stat};
use serde::Serialize;

use crate::zero_hour::combat_import::CombatImport;
use crate::zero_hour::dropped::Dropped;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::{
    HealthChange, IniUpgradeModule, UpgradeEffect,
};
use crate::zero_hour::import_loss::ImportLoss;
use crate::zero_hour::import_name::ImportName;
use crate::zero_hour::import_names::{NamedType, ProjectileNames};
use crate::zero_hour::portable_structure;
use crate::zero_hour::production_import::ProductionImport;
use crate::zero_hour::propaganda_import::PropagandaImport;
use crate::zero_hour::stores::Stores;
use crate::zero_hour::upgrade_drop_cause::UpgradeDropCause;
use crate::zero_hour::upgrade_tag;
use crate::zero_hour::zero_hour_rules::ZeroHourRules;

/// Zero Hour's upgrades (04-capabilities/production.md, An upgrade is a modifier;
/// 04-capabilities/stats.md, A unit type takes modifiers by upgrades; 09-zero-hour.md, Zero Hour's
/// upgrade flags are tags and stats): the modifier of each upgrade a research gives or a module
/// names, which gives nothing of its own; the modifiers of the effects of the types' modules, each
/// shared by the modules of one first trigger and one effect, but for a second life of one type,
/// which adds as the original's second module does; and how many modules convert. It gives each
/// unit type its `upgrades`, an entry of each of its object's modules that converts, as
/// additions, and writes the modules and the objects of sets it drops to the losses.
#[derive(Debug, Default)]
pub(crate) struct UpgradeImport {
    pub(crate) upgrades: BTreeSet<DeclaredName>,
    pub(crate) effects: BTreeMap<DeclaredName, EffectModifier>,
    pub(crate) modules: usize,
}

/// The modifier of a module's effect as the mode's data writes it, `[modifiers.<name>]`: the tag
/// of the set's `PLAYER_UPGRADE` it gives, or what it adds to stats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct EffectModifier {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tags: Vec<DeclaredName>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    stats: BTreeMap<Stat, Number>,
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

impl EffectModifier {
    /// The modifier that gives the tag `tag`.
    fn tagged(tag: &DeclaredName) -> Self {
        Self {
            tags: vec![tag.clone()],
            stats: BTreeMap::new(),
        }
    }

    /// The modifier that gives the tag `tag` and adds `stats`, each by its number.
    fn tagged_adding(tag: &DeclaredName, stats: BTreeMap<Stat, Number>) -> Self {
        Self {
            tags: vec![tag.clone()],
            stats,
        }
    }

    /// The modifier that adds `stats`, each by its number.
    const fn adding(stats: BTreeMap<Stat, Number>) -> Self {
        Self {
            tags: Vec::new(),
            stats,
        }
    }

    /// Its table under `[modifiers]`.
    pub(crate) fn table(&self) -> TomlValue {
        TomlValue::of(self)
    }
}

impl UpgradeImport {
    /// Takes the upgrades the propaganda towers' entries of `propaganda` name
    /// (09-zero-hour.md, A propaganda tower is an aura).
    pub(crate) fn take_propaganda(&mut self, propaganda: &PropagandaImport) {
        self.upgrades.extend(propaganda.named.iter().cloned());
    }

    /// The upgrades of `sources`' rules: the modifier of each research of its production, and
    /// each module of the objects of the types of `names` that converts, of the damage bonuses of
    /// its combat's weapons, each type's entries given it in the additions of `stores`. An error for two upgrades whose names
    /// give one modifier's, and for an effect's modifier of the name of an upgrade's or of a
    /// stage's of its combat, as one table holds them.
    pub(crate) fn of(
        sources: UpgradeSources<'_>,
        names: &ProjectileNames<'_>,
        stores: &mut Stores,
    ) -> Result<Self, ZeroHourError> {
        let UpgradeSources {
            rules,
            production,
            combat,
        } = sources;
        let mut named = BTreeSet::new();
        for upgrade in rules.upgrades.names() {
            let name = ImportName::latin(upgrade).declared();
            if name.is_ok_and(|name| !named.insert(name)) {
                return Err(ZeroHourError::UpgradeName(upgrade.to_owned()));
            }
        }
        let mut import = Self::default();
        let sources = ModuleSources {
            rules,
            bonuses: &combat.bonuses,
        };
        let researched = production.actions.values();
        import
            .upgrades
            .extend(researched.filter_map(|action| action.researched()).cloned());
        for NamedType {
            name,
            object,
            imported,
        } in names.types()
        {
            if !imported.is_projectile() && object.fight().unconverted_sets() > 0 {
                let sets = Dropped::of(&object.name, UpgradeDropCause::Set);
                stores.losses.drop(sets);
            }
            let mut entries = Vec::new();
            for module in object.upgrades() {
                let converted = if imported.is_projectile() {
                    Err(UpgradeDropCause::Projectile)
                } else {
                    import.module(sources, object, module, &entries)
                };
                match converted {
                    Ok(entry) => entries.push(entry),
                    Err(cause) => stores.losses.drop(ImportLoss::UpgradeModule {
                        object: object.name.clone(),
                        class: module.class().to_owned(),
                        cause,
                    }),
                }
            }
            import.modules += entries.len();
            if !entries.is_empty() {
                stores.additions.type_mut(name).upgrades = Some(UpgradesData(entries));
            }
        }
        let mut names = import.upgrades.iter().chain(import.effects.keys());
        let clash = names.find(|&name| {
            combat.modifiers.contains_key(name)
                || (import.upgrades.contains(name) && import.effects.contains_key(name))
        });
        if let Some(clash) = clash {
            return Err(ZeroHourError::UpgradeName(clash.as_str().to_owned()));
        }
        Ok(import)
    }

    /// The entry of `module`, of `object`'s type of the entries `held` before it, its trigger's and
    /// its conflicts' modifiers kept and its effect's made; why the import drops it. A conflict no
    /// file defines is no upgrade any player or object holds, so it keeps nothing from triggering,
    /// and goes. A radar of triggers its object grants itself as it is made holds from its spawn,
    /// of no trigger, and one not `DisableProof` conflicts with its player's shortage of power,
    /// as `Player::disableRadar` turns it off (09-zero-hour.md, The radar falls by an upgrade's
    /// conflict). A life its type holds an entry of already takes the next of `_2`, `_3` and so on
    /// after its name, as each `MaxHealthUpgrade` adds its own, where a tag or a weapon's bonus
    /// is a flag the original sets once however many modules set it.
    fn module(
        &mut self,
        sources: ModuleSources<'_>,
        object: &IniObject,
        module: &IniUpgradeModule,
        held: &[UpgradeData],
    ) -> Result<UpgradeData, UpgradeDropCause> {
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
                EffectModifier::tagged(&names.armor_upgrade),
            ),
            UpgradeEffect::WeaponSet => (
                "weapons".to_owned(),
                EffectModifier::tagged(&names.weapon_upgrade),
            ),
            UpgradeEffect::WeaponBonus => {
                ("bonus".to_owned(), EffectModifier::adding(bonuses.clone()))
            }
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
                (
                    format!("life_{add}"),
                    EffectModifier::adding(BTreeMap::from([life])),
                )
            }
            // The Control Rods add their object's `EnergyBonus` to its power, one modifier of each
            // bonus (09-zero-hour.md, The Control Rods give power).
            UpgradeEffect::PowerPlant => match object.energy_bonus() {
                0 => ("power".to_owned(), EffectModifier::tagged(&tag()?)),
                bonus => {
                    let power = (names.power.clone(), Number::from(i64::from(bonus)));
                    let adding = BTreeMap::from([power]);
                    let effect = EffectModifier::tagged_adding(&tag()?, adding);
                    (format!("power_{bonus}"), effect)
                }
            },
            UpgradeEffect::Radar { .. } => {
                ("radar".to_owned(), EffectModifier::tagged(&names.radar))
            }
            UpgradeEffect::ModelCondition { .. } => {
                let tag = tag()?;
                (tag.as_str().to_owned(), EffectModifier::tagged(&tag))
            }
            UpgradeEffect::SubObjects { .. } => {
                ("subobjects".to_owned(), EffectModifier::tagged(&tag()?))
            }
            // An upgrade that swaps its object's command set gives the tag its look's panel of
            // that set tests (02-engine-core.md, An upgrade swaps a look's panel).
            UpgradeEffect::CommandSet { set: Some(_), .. } => {
                ("commandset".to_owned(), EffectModifier::tagged(&tag()?))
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
                ("created".to_owned(), EffectModifier::tagged(&tag))
            }
            UpgradeEffect::PassengersFire => {
                let tag =
                    portable_structure::fire_tag(module).map_err(|_| UpgradeDropCause::LongName)?;
                let tag = tag.ok_or(UpgradeDropCause::NoCondition)?;
                ("fire".to_owned(), EffectModifier::tagged(&tag))
            }
            UpgradeEffect::ObjectCreation { .. }
            | UpgradeEffect::CommandSet { set: None, .. }
            | UpgradeEffect::Other(_) => {
                return Err(UpgradeDropCause::Effect);
            }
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
        self.upgrades.extend(triggers.iter().cloned());
        self.upgrades.extend(conflicts.iter().cloned());
        self.effects.insert(name.clone(), effect);
        let (triggers, all, conflicts) = match module.effect {
            UpgradeEffect::Radar { disable_proof } => {
                let short = (!disable_proof).then(|| names.underpowered.clone());
                let conflicts = conflicts.into_iter().chain(short).collect();
                if object.grants_itself(module) {
                    (Vec::new(), true, conflicts)
                } else {
                    (triggers, module.all, conflicts)
                }
            }
            _ => (triggers, module.all, conflicts),
        };
        Ok(UpgradeData {
            triggers,
            all,
            conflicts,
            when: None,
            modifier: name,
        })
    }
}

#[cfg(test)]
mod tests;
