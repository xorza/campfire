use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use campfire_actions::{ActionKeys, ListHook, Targeting, TetheredEnd};
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_stats::{HeldSources, StartActionData, UpgradeData};
use campfire_units::Tether;
use campfire_values::{FilterData, Number, RelationSet, Stat};
use campfire_vision::SpyData;
use serde::Serialize;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::error::{NameError, NameSpace};
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_locomotor_set::IniLocomotorSet;
use crate::zero_hour::format::ini::object_ini::ini_minefield_maker::IniMinefieldMaker;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_supply::{SupplyBoost, SupplyGatherer};
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::{
    HealthChange, IniUpgradeModule, UpgradeEffect,
};
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;
use crate::zero_hour::looks::portable_structure;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::loss::upgrade_drop_cause::UpgradeDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::{ModifierClash, ModifierSource};
use crate::zero_hour::rules::claimed_names::ClaimedNames;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::CombatImport;
use crate::zero_hour::stages::drone_import::{DroneImport, DroneSpawn};
use crate::zero_hour::stages::laid_field::LaidField;
use crate::zero_hour::stages::production_import::ProductionImport;
use crate::zero_hour::stages::science_import::ScienceImport;
use crate::zero_hour::stages::upgrade_import::plant_rods::PlantRods;
use crate::zero_hour::stages::upgrade_import::upgrade_spy::UpgradeSpy;
use crate::zero_hour::stages::veterancy_import::VeterancyImport;
use crate::zero_hour::types::import_names::{
    NamedType, PlannedType, ProductionNames, ProjectileNames,
};
use crate::zero_hour::types::mover_import::ImportedMover;
use crate::zero_hour::types::needed_upgrades::NeededUpgrades;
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
/// modifiers' starts cast, by their ids, and the sciences they grant, by their names in the game,
/// whose perks the sciences' stage gives the mode.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct UpgradeImport {
    pub(crate) starts: BTreeMap<DeclaredName, StartAction>,
    pub(crate) sciences: BTreeSet<String>,
}

/// A module converted: its type's entry, the modifier of its effect, which the entry names, the
/// upgrades its triggers and its conflicts name, the start actions its modifiers cast, its
/// effect's first, the other modifiers it gives: the player modifier its effect names, the rods'
/// its start gives or a spy's, and the spies its type holds by it.
#[derive(Debug)]
struct ConvertedModule {
    entry: UpgradeData,
    effect: ImportedModifier,
    upgrades: Vec<DeclaredName>,
    starts: Vec<NamedStart>,
    modifiers: Vec<NamedModifier>,
    spies: Vec<SpyData>,
}

/// A start action, by its id.
#[derive(Debug)]
struct NamedStart {
    id: DeclaredName,
    start: StartAction,
}

/// A start action of its effects, at the unit it starts on: two of one id are compared by their
/// effects, and the mode's data takes its table.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StartAction(Vec<StartEffect>);

impl StartAction {
    /// Its action's table, at the unit it starts on.
    pub(crate) fn table(&self) -> TomlTable {
        let keys = ActionKeys::new(Targeting::Unit(vec![FilterData::all()]));
        let mut table = keys.table(&StartActionData {});
        ListHook::OnResolve.insert(&mut table, TomlValue::of(&self.0));
        table
    }
}

/// The entries a module converts to, one but for an upgradable field's two, and why the import
/// drops the field an upgradable one lays in its place when it does.
#[derive(Debug)]
struct ConvertedModules {
    converted: Vec<ConvertedModule>,
    upgrade_dropped: Option<UpgradeDropCause>,
}

/// An effect of a module's start action as data writes it: of a minefield, the end of the mines
/// of a field it replaces, or the spawn of its own; of a science's grant, its perk; of an
/// unpause, the recharge of its power's action; of a removal, the purge of an upgrade's modifier;
/// of a replace, its type's spawn in its object's place; of a plant's rods, a modifier.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum StartEffect {
    EndTethered {
        unit_type: DeclaredName,
        end: TetheredEnd,
    },
    Spawn(StartSpawn),
    Perk(DeclaredName),
    Recharge {
        actions: Vec<DeclaredName>,
    },
    Purge(PurgedModifier),
    Replace {
        unit_type: DeclaredName,
    },
    Modifier(AppliedModifier),
}

/// What a start spawns: a minefield, or a drone.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
enum StartSpawn {
    Field(LaidField),
    Drone(DroneSpawn),
}

/// A modifier a start applies, `modifier = { id, duration_ms }`.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct AppliedModifier {
    id: DeclaredName,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_ms: Option<Number>,
}

/// A purge's modifier, `purge = { modifier }`.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct PurgedModifier {
    modifier: DeclaredName,
}

/// The field an `Upgradable` minefield lays in place of its own: the upgrade it holds by, and
/// the start action that lays it.
#[derive(Debug)]
struct UpgradedField {
    trigger: DeclaredName,
    start: StartAction,
}

/// What the upgrades' conversion reads: the rules, the researches production converted, the
/// weapons combat converted, and the veterancy's levels.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UpgradeSources<'a> {
    pub(crate) rules: &'a ZeroHourRules,
    pub(crate) production: &'a ProductionImport,
    pub(crate) combat: &'a CombatImport,
    pub(crate) veterancy: &'a VeterancyImport,
}

/// What a module's conversion reads: the rules, production's actions of powers, the stats of the
/// weapons' damage bonuses, each with what a `WeaponBonusUpgrade` adds to it, the unit types the
/// stages made, those of them combat made a mine, and the veterancy's levels.
#[derive(Debug, Clone, Copy)]
struct ModuleSources<'a> {
    rules: &'a ZeroHourRules,
    production: &'a ProductionImport,
    bonuses: &'a BTreeMap<Stat, Number>,
    types: &'a ProjectileNames<'a>,
    mines: &'a BTreeSet<TypeName>,
    veterancy: &'a VeterancyImport,
}

/// The type a module converts for: its name, its object, its mover, and the entries of its
/// modules before it.
#[derive(Debug, Clone, Copy)]
struct ModuleHolder<'a> {
    name: &'a TypeName,
    object: &'a IniObject,
    mover: Option<&'a ImportedMover>,
    held: &'a [UpgradeData],
}

/// A modifier a module converts to, by its name: of an upgraded locomotor set, a player's, or the
/// rods'.
#[derive(Debug)]
struct NamedModifier {
    name: DeclaredName,
    effect: ImportedModifier,
}

/// The modifiers of an upgraded locomotor set: of what it changes its mover by, and of what it
/// changes its hurt by, each none of no change.
#[derive(Debug)]
struct UpgradedSet {
    moving: Option<NamedModifier>,
    hurt: Option<NamedModifier>,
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
            veterancy,
        } = sources;
        // An upgrade whose name passes the bytes a name holds is no error of the mode: each
        // module that names it drops.
        let mut upgrades = ClaimedNames::new(NameSpace::Upgrade);
        for upgrade in rules.upgrades.names() {
            if let Err(clash @ NameError::Clash(_)) = upgrades.claim(upgrade) {
                return Err(clash.into());
            }
        }
        let mines = (stores.additions.iter())
            .filter(|(_, added)| added.mine.is_some())
            .map(|(name, _)| name.clone())
            .collect();
        let sources = ModuleSources {
            rules,
            production,
            bonuses: &combat.bonuses,
            types: names,
            mines: &mines,
            veterancy,
        };
        let mut starts = BTreeMap::new();
        let mut sciences = BTreeSet::new();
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
            // a unit), and a fired type's field at its death its strike's end
            // (04-capabilities/actions.md, A minefield may ring a point).
            let projectile = imported.is_projectile();
            let modules = object.upgrades().iter();
            let mut spies = Vec::new();
            // A spy of no upgrade that waits for its power is the power's (09-zero-hour.md, The
            // CIA's intelligence is a timed spy).
            for module in modules.filter(|module| match &module.effect {
                UpgradeEffect::AutoHeal(_) => false,
                UpgradeEffect::SpyVision(spy) => spy.needs_upgrade || spy.self_powered,
                UpgradeEffect::Minefield(field) => !(projectile && field.on_death),
                _ => true,
            }) {
                let converted = if projectile {
                    Err(UpgradeDropCause::Projectile)
                } else {
                    let holder = ModuleHolder {
                        name,
                        object,
                        mover: imported.mover(),
                        held: &entries,
                    };
                    Self::module(sources, holder, module)
                };
                // A start action of an id another module's start holds lays another field.
                let converted = converted.and_then(|converted| {
                    let starting =
                        || (converted.converted.iter()).flat_map(|converted| &converted.starts);
                    let clash = starting().any(|start| {
                        starts
                            .get(&start.id)
                            .is_some_and(|held| held != &start.start)
                    });
                    if clash {
                        return Err(UpgradeDropCause::FieldClash);
                    }
                    for start in starting() {
                        (starts.entry(start.id.clone())).or_insert_with(|| start.start.clone());
                    }
                    Ok(converted)
                });
                let dropped = |cause| ImportLoss::UpgradeModule {
                    object: object.name.clone(),
                    class: module.class().to_owned(),
                    cause,
                };
                match converted {
                    Ok(ConvertedModules {
                        converted,
                        upgrade_dropped,
                    }) => {
                        if let Some(cause) = upgrade_dropped {
                            stores.losses.drop(dropped(cause));
                        }
                        if let UpgradeEffect::GrantScience {
                            science: Some(science),
                        } = &module.effect
                        {
                            sciences.insert(science.clone());
                        }
                        for mut converted in converted {
                            spies.append(&mut converted.spies);
                            Self::keep(stores, converted, &mut entries)?;
                        }
                    }
                    Err(cause) => stores.losses.drop(dropped(cause)),
                }
            }
            // A gatherer's boost holds while its player holds the upgrade its class names, as
            // `getUpgradedSupplyBoost` asks its player (04-capabilities/production.md, A gatherer's
            // delivery may take a bonus).
            let boost = object.supply().gatherer.and_then(SupplyGatherer::boost);
            if let Some(boost) = boost.filter(|_| production.supply.gather_of(name).is_some()) {
                match Self::boost(rules, boost) {
                    Ok(converted) => Self::keep(stores, converted, &mut entries)?,
                    Err(cause) => stores.losses.drop(ImportLoss::UpgradeModule {
                        object: object.name.clone(),
                        class: "UpgradedSupplyBoost".to_owned(),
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
            if !spies.is_empty() {
                stores.additions.type_mut(name).spies.extend(spies);
            }
        }
        Ok(Self { starts, sciences })
    }

    /// Plans the unit type of the mine of each minefield of an object of a type of `names` whose
    /// shape converts, and of the mine an upgradable one lays in its place, as the crates plan
    /// theirs, so a minefield's start names a type. A mine that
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
        let mines = mines.flat_map(|(_, field)| {
            let upgraded = field.upgraded_mine.as_deref().filter(|_| field.upgradable);
            [field.mine.as_deref(), upgraded].into_iter().flatten()
        });
        let mines = mines.filter_map(|mine| rules.objects.named(mine));
        for mine in mines {
            if let Ok(planned) = PlannedType::of(mine, rules) {
                names.admit(planned).map_err(NameError::from)?;
            }
        }
        Ok(())
    }

    /// The entry of `module`, of `holder`'s type, with its trigger's and its conflicts' upgrades
    /// and its effect's modifier; why the import drops it. A conflict no file defines is no upgrade
    /// any player or object holds, so it keeps nothing from triggering, and goes; a level's upgrade
    /// is the level's modifier, which no upgrade gives (09-zero-hour.md, A veterancy upgrade is its
    /// level's modifier). A radar of triggers its object grants itself as it is made holds from its
    /// spawn, of no trigger, and one not `DisableProof` conflicts with its player's shortage of
    /// power, as `Player::disableRadar` turns it off (09-zero-hour.md, The radar falls by an
    /// upgrade's conflict). A life its type holds an entry of already takes the next of `_2`, `_3`
    /// and so on after its name, as each `MaxHealthUpgrade` adds its own, where a tag or a weapon's
    /// bonus is a flag the original sets once however many modules set it. An upgradable field
    /// whose upgraded field drops keeps its own mines past its upgraded trigger. A drone's
    /// modifier, named after its drone, spawns the drone as it starts.
    fn module(
        sources: ModuleSources<'_>,
        holder: ModuleHolder<'_>,
        module: &IniUpgradeModule,
    ) -> Result<ConvertedModules, UpgradeDropCause> {
        let ModuleSources {
            rules,
            production,
            bonuses,
            types,
            veterancy,
            ..
        } = sources;
        let ModuleHolder {
            name: object_name,
            object,
            mover,
            held,
        } = holder;
        let declared = |name: &str| {
            ImportName::latin(name)
                .declared()
                .map_err(|_| UpgradeDropCause::LongName)
        };
        let modifier = |name: &str| {
            veterancy
                .level_modifier(name)
                .map_or_else(|| declared(name), |level| Ok(level.clone()))
        };
        let upgrade = |name: &String| rules.upgrades.get(name).is_some();
        let known = |name: &&String| upgrade(name) || veterancy.level_modifier(name).is_some();
        let Some(first) = module.triggers.first() else {
            return Err(UpgradeDropCause::NoUpgrade);
        };
        if !module.triggers.iter().all(|name| known(&name)) {
            return Err(UpgradeDropCause::NoUpgrade);
        }
        let triggers = module
            .triggers
            .iter()
            .map(|name| modifier(name))
            .collect::<Result<Vec<_>, _>>()?;
        let conflicts = module.conflicts.iter();
        let conflicts = conflicts
            .filter(known)
            .map(|name| modifier(name))
            .collect::<Result<Vec<_>, _>>()?;
        let upgrades = (module.triggers.iter().chain(&module.conflicts))
            .chain(&module.removes)
            .filter(|name| upgrade(name))
            .map(|name| declared(name))
            .collect::<Result<Vec<_>, _>>()?;
        // A module removes its upgrades from its object as it runs, before its effect, as
        // `processUpgradeRemoval` does: its start purges each first (09-zero-hour.md, An
        // upgrade's set builds what it shows).
        let removed = (module.removes.iter())
            .filter(|name| upgrade(name))
            .map(|name| declared(name))
            .collect::<Result<Vec<_>, _>>()?;
        if module.effect == UpgradeEffect::LocomotorSet {
            let set = Self::upgraded_set(rules, object, mover)?;
            let below = game_float::to_share(rules.game_data.really_damaged_threshold)
                .ok_or(UpgradeDropCause::BadNumber)?;
            // The set's change stays, as the original's set does once upgraded; its hurt's holds
            // while its unit is hurt.
            let converted = [(set.moving, None), (set.hurt, Some(below))]
                .into_iter()
                .filter_map(|(modifier, below)| {
                    let NamedModifier { name, effect } = modifier?;
                    let entry = UpgradeData {
                        triggers: triggers.clone(),
                        all: module.all,
                        sources: NonZeroU32::MIN,
                        conflicts: conflicts.clone(),
                        when: None,
                        below,
                        stays: below.is_none(),
                        modifier: name,
                    };
                    Some(ConvertedModule {
                        entry,
                        effect,
                        upgrades: upgrades.clone(),
                        starts: Vec::new(),
                        modifiers: Vec::new(),
                        spies: Vec::new(),
                    })
                })
                .collect();
            return Ok(ConvertedModules {
                converted,
                upgrade_dropped: (!removed.is_empty()).then_some(UpgradeDropCause::Removes),
            });
        }
        let names = &rules.names;
        // A drone's upgrade spawns it as it starts, by a modifier named after its drone, which
        // every upgrade that makes it shares, as one upgrade makes another drone of the Laser
        // general's vehicles (09-zero-hour.md, A drone is its upgrade's spawn).
        let drone = DroneImport::drone(module, rules)
            .map(|drone| TypeName::of(drone).map_err(|_| UpgradeDropCause::NoSlave))
            .transpose()?;
        let tag = || {
            let tag = upgrade_tag::of(module).map_err(|_| UpgradeDropCause::LongName)?;
            tag.ok_or(UpgradeDropCause::NoCondition)
        };
        // A spy holds by its tag, which its upgrade gives for good or for its times, on its type's
        // sight (09-zero-hour.md, A satellite hack is its upgrade's spy).
        let spy = match &module.effect {
            UpgradeEffect::SpyVision(spy) => {
                if !object.sees() {
                    return Err(UpgradeDropCause::NoSight);
                }
                let converted = UpgradeSpy::of(spy, first)?;
                let spies = converted.spies(&rules.names, spy)?;
                Some((converted, spies))
            }
            _ => None,
        };
        // A science's grant gives the perk of its science, of a game of ranks, which holds
        // perks (04-capabilities/progression.md, A perk is an effect).
        let granted = match &module.effect {
            UpgradeEffect::GrantScience { science } => {
                let science = (science.as_deref())
                    .filter(|&science| rules.sciences.named(science).is_some())
                    .filter(|_| rules.ranks.ranks().next().is_some())
                    .ok_or(UpgradeDropCause::NoScience)?;
                let perk = ScienceImport::perk_name(science);
                Some(perk.map_err(|_| UpgradeDropCause::LongName)?)
            }
            _ => None,
        };
        // An unpause starts its power's countdown again, the recharge of its object's action of the
        // power, as `pauseCountdown(false)` ends the pause its power started with; one of a power
        // that starts with none changes nothing (04-capabilities/actions.md, A recharge may name
        // its actions).
        let unpaused = match &module.effect {
            UpgradeEffect::UnpausePower { power } => {
                let power = power.as_deref().ok_or(UpgradeDropCause::NoPower)?;
                if !object.starts_paused(power) {
                    return Ok(ConvertedModules {
                        converted: Vec::new(),
                        upgrade_dropped: None,
                    });
                }
                let action = production.power_action(object_name, power);
                Some(action.ok_or(UpgradeDropCause::NoPower)?.clone())
            }
            _ => None,
        };
        // A cost modifier gives its carrier's player the modifier of its kinds and its share, which
        // every module of the same pair gives, held once however many units give it, as
        // `addKindOfProductionCostChange` counts a pair it holds (04-capabilities/production.md, A
        // player's modifiers may change its prices).
        let player = match &module.effect {
            &UpgradeEffect::CostModifier { kinds, share } => {
                Some(Self::cost_change(names, kinds, share)?)
            }
            _ => None,
        };
        // A plant's rods extend as its upgrade comes, those of a plant of no `PowerPlantUpdate`
        // not at all (09-zero-hour.md, The rods extend for a time).
        let rods = match module.effect {
            UpgradeEffect::PowerPlant => object.rods_ms().map(PlantRods::new),
            _ => None,
        };
        // A replace's type stands in its object's place, by a modifier named after the type, which
        // every upgrade that replaces by it shares (04-capabilities/actions.md, A replace is an
        // effect).
        let replacement = match &module.effect {
            UpgradeEffect::ReplaceObject { object } => {
                let object = (object.as_deref())
                    .and_then(|object| rules.objects.named(object))
                    .ok_or(UpgradeDropCause::NoReplacement)?;
                let name = TypeName::of(object).map_err(|_| UpgradeDropCause::NoReplacement)?;
                if !types.has(&name) {
                    return Err(UpgradeDropCause::NoReplacement);
                }
                Some(name)
            }
            _ => None,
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
                0 => ("power".to_owned(), ImportedModifier::default()),
                bonus => {
                    let power = (names.power.clone(), Number::from(i64::from(bonus)));
                    (format!("power_{bonus}"), ImportedModifier::adding([power]))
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
            // that set tests (12-client.md, An upgrade swaps a look's panel).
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
            UpgradeEffect::ObjectCreation { .. } if drone.is_some() => {
                ("launch".to_owned(), ImportedModifier::default())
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
            UpgradeEffect::LocomotorSet => unreachable!("a locomotor set converts on its own"),
            // A scalar adds to the stat that scales the veterancy's gains, one modifier of each
            // scalar (04-capabilities/progression.md, A track may scale its gains).
            UpgradeEffect::ExperienceScalar { add } => {
                let add = game_float::to_num(add).map_err(|_| UpgradeDropCause::BadNumber)?;
                let named = add.to_string().replace('-', "minus_").replace('.', "_");
                let scale = (names.xp_scale.clone(), Number::from(add));
                (format!("xp_{named}"), ImportedModifier::adding([scale]))
            }
            UpgradeEffect::GrantScience { .. } => {
                let perk = granted.as_ref().expect("a grant's perk");
                (perk.as_str().to_owned(), ImportedModifier::default())
            }
            // Its unit holds the tag its power's cast tests (04-capabilities/actions.md, A recharge
            // may name its actions).
            UpgradeEffect::UnpausePower { .. } => {
                let action = unpaused.as_ref().expect("an unpause's action");
                let tag =
                    NeededUpgrades::unpaused(action).map_err(|_| UpgradeDropCause::LongName)?;
                ("unpause".to_owned(), ImportedModifier::tagged(&tag))
            }
            UpgradeEffect::ReplaceObject { .. } => {
                ("replace".to_owned(), ImportedModifier::default())
            }
            UpgradeEffect::CostModifier { .. } => {
                let given = player.as_ref().expect("a cost modifier's player modifier");
                let effect = ImportedModifier {
                    player: Some(given.name.clone()),
                    ..ImportedModifier::default()
                };
                ("cost".to_owned(), effect)
            }
            // Decoys draw while their tag holds (04-capabilities/actions.md, A type may
            // throw decoys).
            UpgradeEffect::Countermeasures(_) => {
                ("decoys".to_owned(), ImportedModifier::tagged(&tag()?))
            }
            UpgradeEffect::AutoHeal(_) => unreachable!("a heal is the heals' stage's"),
            UpgradeEffect::Minefield(_) => ("minefield".to_owned(), ImportedModifier::default()),
            UpgradeEffect::SpyVision(_) => {
                let (spy, _) = spy.as_ref().expect("a spy's conversion");
                ("spy".to_owned(), spy.effect())
            }
        };
        let adds = matches!(module.effect, UpgradeEffect::MaxHealth { .. });
        // An unpause's modifier is named after its action, which every upgrade that unpauses it
        // shares.
        let named = match (&drone, &unpaused, &replacement) {
            (Some(drone), _, _) => ImportName::of(drone.declared().as_str().as_bytes()),
            (None, Some(action), _) => ImportName::of(action.as_str().as_bytes()),
            (None, None, Some(replacement)) => {
                ImportName::of(replacement.declared().as_str().as_bytes())
            }
            (None, None, None) => ImportName::latin(first),
        };
        let mut name = named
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
        // A minefield's modifier lays its mines as it starts, by its start action of its own name,
        // once its object is built, as no upgrade module runs under construction
        // (`Object::updateUpgradeModules`; 04-capabilities/actions.md, A minefield is a border of
        // spawns), and an upgradable one's, of its upgraded trigger too, lays the upgraded field
        // in its place, which its own then conflicts with (09-zero-hour.md, EMP mines
        // replace a field).
        let mut upgrade_dropped = None;
        // A start the module's own effect gives, after its purges, or of its purges alone; a
        // field's and a drone's start purges nothing, as no module of the data that lays one
        // removes an upgrade.
        let starting = |own: Option<StartEffect>| {
            let purges = (removed.iter()).map(|modifier| {
                StartEffect::Purge(PurgedModifier {
                    modifier: modifier.clone(),
                })
            });
            let effects: Vec<StartEffect> = purges.chain(own).collect();
            (!effects.is_empty()).then_some(StartAction(effects))
        };
        let started = |effect: ImportedModifier| ImportedModifier {
            start_action: Some(name.clone()),
            ..effect
        };
        let (effect, start, when, upgraded) = match (&module.effect, &drone) {
            (UpgradeEffect::Minefield(field), _) => {
                Self::field_shape(field)?;
                let mine = field.mine.as_deref().ok_or(UpgradeDropCause::NoMine)?;
                let start = Self::minefield(sources, field, mine, None)?;
                if !removed.is_empty() {
                    upgrade_dropped = Some(UpgradeDropCause::Removes);
                }
                let upgraded = field
                    .upgradable
                    .then(|| Self::upgraded_field(sources, module, field, mine))
                    .and_then(|upgraded| {
                        upgraded.map_err(|cause| upgrade_dropped = Some(cause)).ok()
                    });
                (
                    started(effect),
                    Some(start),
                    Some(names.built.clone()),
                    upgraded,
                )
            }
            (_, Some(drone)) => {
                let spawn = DroneImport::start(drone, types)?;
                let start = StartAction(vec![StartEffect::Spawn(StartSpawn::Drone(spawn))]);
                if !removed.is_empty() {
                    upgrade_dropped = Some(UpgradeDropCause::Removes);
                }
                (started(effect), Some(start), None, None)
            }
            (UpgradeEffect::GrantScience { .. }, None) => {
                let perk = granted.expect("a grant's perk");
                let start = starting(Some(StartEffect::Perk(perk)));
                (started(effect), start, None, None)
            }
            (UpgradeEffect::UnpausePower { .. }, None) => {
                let action = unpaused.expect("an unpause's action");
                let recharge = StartEffect::Recharge {
                    actions: vec![action],
                };
                (started(effect), starting(Some(recharge)), None, None)
            }
            (UpgradeEffect::ReplaceObject { .. }, None) => {
                let replacement = replacement.as_ref().expect("a replace's type");
                let replace = StartEffect::Replace {
                    unit_type: replacement.declared().clone(),
                };
                (started(effect), starting(Some(replace)), None, None)
            }
            // A plant's upgrade runs once it is built, as no upgrade module runs under
            // construction (`Object::updateUpgradeModules`), and extends its rods.
            (UpgradeEffect::PowerPlant, None) => {
                let start = starting(rods.map(PlantRods::extend));
                let effect = if start.is_some() {
                    started(effect)
                } else {
                    effect
                };
                (effect, start, Some(names.built.clone()), None)
            }
            (UpgradeEffect::SpyVision(_), None) => {
                let (spy, _) = spy.as_ref().expect("a spy's conversion");
                match starting(spy.start()) {
                    Some(start) => (started(effect), Some(start), None, None),
                    None => (effect, None, None, None),
                }
            }
            _ => match starting(None) {
                Some(start) => (started(effect), Some(start), None, None),
                None => (effect, None, None, None),
            },
        };
        // An entry stays once met, as `UpgradeMux` runs a module once, but a radar's, which falls
        // while its player is short of power (04-capabilities/stats.md, An upgrade may stay;
        // 09-zero-hour.md, The radar falls by an upgrade's conflict).
        let stays = !matches!(module.effect, UpgradeEffect::Radar { .. });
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
        let own_start = |start| NamedStart {
            id: name.clone(),
            start,
        };
        let mut starts: Vec<NamedStart> = start.map(own_start).into_iter().collect();
        let mut modifiers: Vec<NamedModifier> = player.into_iter().collect();
        if rods.is_some() {
            starts.push(PlantRods::expire());
            modifiers.extend(PlantRods::modifiers());
        }
        let spies = match spy {
            Some((spy, spies)) => {
                starts.extend(spy.starts());
                modifiers.extend(spy.modifiers());
                spies
            }
            None => Vec::new(),
        };
        let Some(UpgradedField {
            trigger: upgrade,
            start: replaced,
        }) = upgraded
        else {
            let converted = vec![ConvertedModule {
                entry: UpgradeData {
                    triggers,
                    all,
                    sources: NonZeroU32::MIN,
                    conflicts,
                    when,
                    below: None,
                    stays,
                    modifier: name,
                },
                effect,
                upgrades,
                starts,
                modifiers,
                spies,
            }];
            return Ok(ConvertedModules {
                converted,
                upgrade_dropped,
            });
        };
        let replacing = ImportName::of(upgrade.as_str().as_bytes())
            .suffixed(&suffix)
            .map_err(|_| UpgradeDropCause::LongName)?;
        let upgraded = ConvertedModule {
            entry: UpgradeData {
                triggers: triggers.iter().chain([&upgrade]).cloned().collect(),
                all: true,
                sources: NonZeroU32::MIN,
                conflicts: conflicts.clone(),
                when: when.clone(),
                below: None,
                stays,
                modifier: replacing.clone(),
            },
            effect: ImportedModifier {
                start_action: Some(replacing.clone()),
                ..ImportedModifier::default()
            },
            upgrades: vec![upgrade.clone()],
            starts: vec![NamedStart {
                id: replacing,
                start: replaced,
            }],
            modifiers: Vec::new(),
            spies: Vec::new(),
        };
        let own = ConvertedModule {
            entry: UpgradeData {
                triggers,
                all,
                sources: NonZeroU32::MIN,
                conflicts: conflicts.into_iter().chain([upgrade.clone()]).collect(),
                when,
                below: None,
                stays,
                modifier: name,
            },
            effect,
            upgrades: upgrades.into_iter().chain([upgrade]).collect(),
            starts,
            modifiers,
            spies,
        };
        Ok(ConvertedModules {
            converted: vec![own, upgraded],
            upgrade_dropped: None,
        })
    }

    /// Keeps `converted`: its effect's modifier and its others in `stores`, the modifier of each
    /// upgrade it names, and its entry among `entries`; an error for a name another modifier
    /// took.
    fn keep(
        stores: &mut Stores,
        converted: ConvertedModule,
        entries: &mut Vec<UpgradeData>,
    ) -> Result<(), ModifierClash> {
        let ConvertedModule {
            entry,
            effect,
            upgrades,
            starts: _,
            modifiers,
            spies: _,
        } = converted;
        let effects = ModifierSource::UpgradeEffect;
        (stores.modifiers).insert(effects, entry.modifier.clone(), effect)?;
        for NamedModifier { name, effect } in modifiers {
            (stores.modifiers).insert(effects, name, effect)?;
        }
        for name in upgrades {
            (stores.modifiers).insert(
                ModifierSource::Upgrade,
                name,
                ImportedModifier::default(),
            )?;
        }
        entries.push(entry);
        Ok(())
    }

    /// The entry of a gatherer's `boost`, of `rules`: of the upgrade it names, held while met, as
    /// the original asks its player each delivery, of a modifier named after the upgrade and the
    /// boost that adds the boost to the supply bonus; a cause for an upgrade no file defines, or
    /// a boost below 0, which would take money off a delivery.
    fn boost(
        rules: &ZeroHourRules,
        boost: SupplyBoost,
    ) -> Result<ConvertedModule, UpgradeDropCause> {
        if rules.upgrades.get(boost.upgrade).is_none() {
            return Err(UpgradeDropCause::NoUpgrade);
        }
        let amount = u32::try_from(boost.amount).map_err(|_| UpgradeDropCause::BadNumber)?;
        let upgrade = ImportName::latin(boost.upgrade)
            .declared()
            .map_err(|_| UpgradeDropCause::LongName)?;
        let modifier = ImportName::of(upgrade.as_str().as_bytes())
            .suffixed(&format!("supply_{amount}"))
            .map_err(|_| UpgradeDropCause::LongName)?;
        let bonus = (
            rules.names.supply_bonus.clone(),
            Number::from(i64::from(amount)),
        );
        Ok(ConvertedModule {
            entry: UpgradeData {
                triggers: vec![upgrade.clone()],
                all: false,
                sources: NonZeroU32::MIN,
                conflicts: Vec::new(),
                when: None,
                below: None,
                stays: false,
                modifier,
            },
            effect: ImportedModifier::adding([bonus]),
            upgrades: vec![upgrade],
            starts: Vec::new(),
            modifiers: Vec::new(),
            spies: Vec::new(),
        })
    }

    /// The player modifier of a `CostModifierUpgrade` of `kinds` and `share`: of `names`' cost
    /// scale, that `share` adds to, held on the friendly units of every tag of `kinds`, as
    /// `TEST_KINDOFMASK_MULTI` tests a type's kinds, from one giver, as
    /// `addKindOfProductionCostChange` counts an identical change once, and named after them and
    /// the share, as the shortest decimal that reads back as it.
    fn cost_change(
        names: &RulesNames,
        kinds: KindMask,
        share: f32,
    ) -> Result<NamedModifier, UpgradeDropCause> {
        let tags = names
            .mask_tags(kinds, false)
            .ok_or(UpgradeDropCause::Kinds)?;
        let named = share.to_string().replace('-', "minus_").replace('.', "_");
        let share = game_float::to_num(share).map_err(|_| UpgradeDropCause::BadNumber)?;
        let mut name = "cost".to_owned();
        for tag in &tags {
            name.push('_');
            name.push_str(tag.name.as_str());
        }
        let name = ImportName::latin(&format!("{name}_{named}"))
            .declared()
            .map_err(|_| UpgradeDropCause::LongName)?;
        let effect = ImportedModifier {
            affects: Some(FilterData {
                relations: RelationSet::Allies,
                tags,
            }),
            held_sources: Some(HeldSources::One),
            ..ImportedModifier::adding([(names.cost_scale.clone(), Number::from(share))])
        };
        Ok(NamedModifier { name, effect })
    }

    /// The modifiers of an object's `LocomotorSetUpgrade`, of `mover`, its mover by its own set's
    /// first locomotor that drives it, and of the first of its `SET_NORMAL_UPGRADED` that does,
    /// each named after the upgraded locomotor and its own, as the types of one pair share one
    /// change, its hurt's `_hurt` after (09-zero-hour.md, An upgraded locomotor is a modifier);
    /// why the import drops the module.
    fn upgraded_set<'r>(
        rules: &'r ZeroHourRules,
        object: &'r IniObject,
        mover: Option<&ImportedMover>,
    ) -> Result<UpgradedSet, UpgradeDropCause> {
        let drives = |names: &'r [String]| {
            names.iter().find_map(|name| {
                let locomotor = rules.locomotors.get(name)?;
                locomotor.drives().then_some((name, locomotor))
            })
        };
        let (Some(mover), Some((own_name, own)), Some((by_name, by))) = (
            mover,
            drives(object.locomotors()),
            drives(object.locomotor_set(IniLocomotorSet::NormalUpgraded)),
        ) else {
            return Err(UpgradeDropCause::Locomotor);
        };
        let threshold = rules.game_data.really_damaged_threshold;
        let upgraded = ImportedMover::of(object, by, threshold)
            .map_err(|_| UpgradeDropCause::BadNumber)?
            .ok_or(UpgradeDropCause::Locomotor)?;
        let change =
            (mover.set_change(own, &upgraded, by)).map_err(|_| UpgradeDropCause::BadNumber)?;
        let name = ImportName::latin(&format!("{by_name}_{own_name}"));
        let long = |_| UpgradeDropCause::LongName;
        let moving = change.moving.map(|moving| {
            let name = name.declared().map_err(long)?;
            Ok(NamedModifier {
                name,
                effect: moving.modifier(),
            })
        });
        let hurt = change.hurt.map(|hurt| {
            let name = name.suffixed("hurt").map_err(long)?;
            Ok(NamedModifier {
                name,
                effect: hurt.change.modifier(),
            })
        });
        Ok(UpgradedSet {
            moving: moving.transpose()?,
            hurt: hurt.transpose()?,
        })
    }

    /// The field the upgradable minefield `field` of `module`, of the mine `mine`, lays in its
    /// place: its `UpgradedTriggeredBy`, and its start action, which ends the mines of `mine`
    /// tethered to its unit with no death, as `GenerateMinefieldBehavior::update` destroys them,
    /// and lays the field of its `UpgradedMineName`; why the import drops the module.
    fn upgraded_field(
        sources: ModuleSources<'_>,
        module: &IniUpgradeModule,
        field: &IniMinefieldMaker,
        mine: &str,
    ) -> Result<UpgradedField, UpgradeDropCause> {
        let rules = sources.rules;
        let trigger = (field.upgraded_trigger.as_deref())
            .filter(|&trigger| rules.upgrades.get(trigger).is_some())
            .ok_or(UpgradeDropCause::FieldUpgrade)?;
        let upgraded = field
            .upgraded_mine
            .as_deref()
            .ok_or(UpgradeDropCause::FieldUpgrade)?;
        if module.triggers.len() > 1 && !module.all {
            return Err(UpgradeDropCause::FieldUpgrade);
        }
        let trigger = ImportName::latin(trigger)
            .declared()
            .map_err(|_| UpgradeDropCause::LongName)?;
        let start = Self::minefield(sources, field, upgraded, Some(mine))?;
        Ok(UpgradedField { trigger, start })
    }

    /// The start action of the minefield `field` of the mine `mine`: at the unit it starts on, it
    /// ends with no death the mines of `replaces` tethered to it when it is given, and lays its
    /// field, as `LaidField::of` lays it, tethered to it as an orphan, as `MinefieldBehavior` finds
    /// its producer (04-capabilities/actions.md, A tie names its end); why the import drops it.
    fn minefield(
        sources: ModuleSources<'_>,
        field: &IniMinefieldMaker,
        mine: &str,
        replaces: Option<&str>,
    ) -> Result<StartAction, UpgradeDropCause> {
        let ModuleSources {
            rules,
            types,
            mines,
            ..
        } = sources;
        let typed = |mine: &str| {
            let object = rules.objects.named(mine).ok_or(UpgradeDropCause::NoMine)?;
            let name = TypeName::of(object).map_err(|_| UpgradeDropCause::NoMine)?;
            if types.has(&name) && mines.contains(&name) {
                Ok((object, name.declared().clone()))
            } else {
                Err(UpgradeDropCause::NoMine)
            }
        };
        let mine = typed(mine)?;
        let ended = replaces.map(typed).transpose()?;
        let laid = LaidField::of(rules, field, mine);
        let mut laid = laid.ok_or(UpgradeDropCause::BadNumber)?;
        let ended = ended.map(|(_, unit_type)| StartEffect::EndTethered {
            unit_type,
            end: TetheredEnd::Leaves,
        });
        laid.tethered = Some(Tether::Orphans);
        let laid = StartEffect::Spawn(StartSpawn::Field(laid));
        let effects: Vec<_> = ended.into_iter().chain([laid]).collect();
        Ok(StartAction(effects))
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

mod plant_rods;
mod upgrade_spy;

#[cfg(test)]
mod tests;
