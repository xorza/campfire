use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::num::NonZeroU32;

use campfire_actions::{ActionKeys, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_stats::{StartActionData, UpgradeData};
use campfire_values::{FilterData, Number, Stat};
use serde::Serialize;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::error::{NameError, NameSpace};
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_minefield_maker::IniMinefieldMaker;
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
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::CombatImport;
use crate::zero_hour::stages::production_import::ProductionImport;
use crate::zero_hour::types::import_names::{
    NamedType, PlannedType, ProductionNames, ProjectileNames,
};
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
/// and writes the modules and the objects of sets it drops to the losses; and the actions its
/// modifiers' starts cast, by their ids.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct UpgradeImport {
    pub(crate) starts: BTreeMap<DeclaredName, TomlTable>,
}

/// A module converted: its type's entry, the modifier of its effect, which the entry names, the
/// upgrades its triggers and its conflicts name, and the table of the action its modifier's
/// start casts, which the modifier names.
#[derive(Debug)]
struct ConvertedModule {
    entry: UpgradeData,
    effect: ImportedModifier,
    upgrades: Vec<DeclaredName>,
    start: Option<TomlTable>,
}

/// A spawn of a minefield's start action as data writes it.
#[derive(Debug, Serialize)]
struct LaidMines<'a> {
    spawn: LaidSpawn<'a>,
}

#[derive(Debug, Serialize)]
struct LaidSpawn<'a> {
    unit_type: &'a DeclaredName,
    border: LaidBorder,
    clear: LaidClear<'a>,
}

#[derive(Debug, Serialize)]
struct LaidBorder {
    spacing: Num,
    reach: Num,
}

#[derive(Debug, Serialize)]
struct LaidClear<'a> {
    radius: Num,
    of: &'a FilterData,
}

/// What the upgrades' conversion reads: the rules, the researches production converted, and the
/// weapons combat converted.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UpgradeSources<'a> {
    pub(crate) rules: &'a ZeroHourRules,
    pub(crate) production: &'a ProductionImport,
    pub(crate) combat: &'a CombatImport,
}

/// What a module's conversion reads: the rules, the stats of the weapons' damage bonuses, each
/// with what a `WeaponBonusUpgrade` adds to it, and the unit types the stages made.
#[derive(Debug, Clone, Copy)]
struct ModuleSources<'a> {
    rules: &'a ZeroHourRules,
    bonuses: &'a BTreeMap<Stat, Number>,
    types: &'a ProjectileNames<'a>,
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
    ) -> Result<Self, ZeroHourError> {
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
            types: names,
        };
        let mut starts = BTreeMap::new();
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
                // A start action of an id another module's start holds lays another field.
                let converted = converted.and_then(|converted| {
                    let (Some(id), Some(start)) =
                        (&converted.effect.start_action, &converted.start)
                    else {
                        return Ok(converted);
                    };
                    match starts.entry(id.clone()) {
                        Entry::Vacant(free) => {
                            free.insert(start.clone());
                            Ok(converted)
                        }
                        Entry::Occupied(held) if held.get() == start => Ok(converted),
                        Entry::Occupied(_) => Err(UpgradeDropCause::FieldClash),
                    }
                });
                match converted {
                    Ok(ConvertedModule {
                        entry,
                        effect,
                        upgrades,
                        start: _,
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
        Ok(Self { starts })
    }

    /// Plans the unit type of the mine of each minefield of an object of a type of `names` whose
    /// shape converts, as the crates plan theirs, so a minefield's start names a type. A mine that
    /// gives no unit type is no type, and its fields drop as they convert. An error for a type's
    /// name another object took.
    pub(crate) fn plan<'r>(
        rules: &'r ZeroHourRules,
        names: &mut ProductionNames<'r>,
    ) -> Result<(), ZeroHourError> {
        let typed = names.typed_objects();
        let fields = typed
            .iter()
            .flat_map(|typed| typed.object.minefield_makers());
        let mines = fields.filter(|(_, field)| Self::field_shape(field).is_ok());
        let mines = mines.filter_map(|(_, field)| rules.objects.named(field.mine.as_deref()?));
        for mine in mines {
            if let Ok(planned) = PlannedType::of(mine, rules) {
                names.admit(planned).map_err(NameError::from)?;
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
        let ModuleSources { rules, bonuses, .. } = sources;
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
            // Decoys draw while their tag holds (04-capabilities/actions.md, A type may
            // throw decoys).
            UpgradeEffect::Countermeasures(_) => {
                ("decoys".to_owned(), ImportedModifier::tagged(&tag()?))
            }
            UpgradeEffect::AutoHeal(_) => unreachable!("a heal is the heals' stage's"),
            UpgradeEffect::Minefield(_) => ("minefield".to_owned(), ImportedModifier::default()),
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
        // A minefield's modifier lays its mines as it starts, by its start action of its own name,
        // once its object is built, as no upgrade module runs under construction
        // (`Object::updateUpgradeModules`; demolitions-and-mines.md, A minefield is a border of
        // spawns).
        let (effect, start, when) = match &module.effect {
            UpgradeEffect::Minefield(field) => {
                let start = Self::minefield(sources, field)?;
                let effect = ImportedModifier {
                    start_action: Some(name.clone()),
                    ..effect
                };
                (effect, Some(start), Some(names.built.clone()))
            }
            _ => (effect, None, None),
        };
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
                when,
                modifier: name,
            },
            effect,
            upgrades,
            start,
        })
    }

    /// The start action of the minefield `field`: at the unit it starts on, it spawns its mine in
    /// rings a mine's width apart about the unit's body out to its distance, the shipped
    /// `StandardMinefieldDistance` for none, and none where a structure stands within its share
    /// of a mine's radius, `SkipIfThisMuchUnderStructure`, as `placeMinesAroundCircle` and
    /// `placeMineAt` lay them; why the import drops it.
    fn minefield(
        sources: ModuleSources<'_>,
        field: &IniMinefieldMaker,
    ) -> Result<TomlTable, UpgradeDropCause> {
        let ModuleSources { rules, types, .. } = sources;
        Self::field_shape(field)?;
        let mine = (field.mine.as_deref())
            .and_then(|mine| rules.objects.named(mine))
            .ok_or(UpgradeDropCause::NoMine)?;
        let mine_type = TypeName::of(mine).map_err(|_| UpgradeDropCause::NoMine)?;
        if !types.has(&mine_type) {
            return Err(UpgradeDropCause::NoMine);
        }
        let radius = mine.geometry().bounding_circle();
        let num = |value: f32| {
            game_float::to_num(value)
                .ok()
                .filter(|&value| value >= Num::ZERO)
                .ok_or(UpgradeDropCause::BadNumber)
        };
        let spacing = num(radius * 2.0)?;
        if spacing == Num::ZERO {
            return Err(UpgradeDropCause::BadNumber);
        }
        let reach = num(field.distance.unwrap_or(rules.game_data.minefield_distance))?;
        let clear = num(radius * field.under_structure)?;
        let keys = ActionKeys::new(Targeting::Unit(vec![FilterData::all()]));
        let mut table = keys.table(&StartActionData {});
        let laid = LaidMines {
            spawn: LaidSpawn {
                unit_type: mine_type.declared(),
                border: LaidBorder { spacing, reach },
                clear: LaidClear {
                    radius: clear,
                    of: &rules.names.structures,
                },
            },
        };
        table.insert("on_resolve".to_owned(), TomlValue::of(&[laid]));
        Ok(table)
    }

    /// Whether the import lays the minefield `field`: as its object's upgrade, in circles about
    /// its body, with nothing at its center, as every one of the game's upgrades lays one; else
    /// why it drops.
    const fn field_shape(field: &IniMinefieldMaker) -> Result<(), UpgradeDropCause> {
        if field.on_death {
            Err(UpgradeDropCause::FieldAtDeath)
        } else if !(field.smart_border && field.circular && field.skips_interior) {
            Err(UpgradeDropCause::FieldShape)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;
