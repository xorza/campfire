use std::collections::BTreeMap;

use campfire_actions::{ActionKeys, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_combat::DeathActionData;
use campfire_common::DeclaredName;
use campfire_math::{Distance, Num};
use campfire_production::{
    FollowData, FollowGuardData, FollowMendData, FollowReachData, RepairData,
};
use campfire_stats::StartActionData;
use campfire_units::Tether;
use campfire_values::{FilterData, RelationSet, Share};
use serde::Serialize;

use crate::zero_hour::error::{NameError, ZeroHourError};
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::creation_list_ini::CreationNugget;
use crate::zero_hour::format::ini::death_type::{DeathType, DeathTypes};
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_slaved::IniSlaved;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_die::IniUpgradeDie;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::{
    IniUpgradeModule, UpgradeEffect,
};
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::slave_drop_cause::SlaveDropCause;
use crate::zero_hour::loss::upgrade_drop_cause::UpgradeDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::import_names::{
    NamedType, PlannedType, ProductionNames, ProjectileNames,
};
use crate::zero_hour::types::stores::Stores;

/// Zero Hour's drones: each type's `SlavedUpdate` as its `follow` and its `repair`, and each
/// `UpgradeDie` as a death action that purges its upgrade's modifier from its maker, by its id; the
/// upgrades' spawns of them are the upgrade import's, of `DroneImport::start` (09-zero-hour.md, A
/// `SlavedUpdate` is a follow; 09-zero-hour.md, A drone's death frees its upgrade).
#[derive(Debug, Default, PartialEq)]
pub(crate) struct DroneImport {
    pub(crate) deaths: BTreeMap<DeclaredName, TomlTable>,
}

/// A drone's spawn as data writes it, `{ spawn = { unit_type, tethered } }`.
#[derive(Debug, Serialize)]
struct DroneLaunch<'a> {
    spawn: DroneLaunchSpawn<'a>,
}

#[derive(Debug, Serialize)]
struct DroneLaunchSpawn<'a> {
    unit_type: &'a DeclaredName,
    tethered: Tether,
}

/// An upgrade's release as data writes it, `{ purge = { modifier }, to = "maker" }`.
#[derive(Debug, Serialize)]
struct Freed<'a> {
    purge: FreedPurge<'a>,
    to: &'static str,
}

#[derive(Debug, Serialize)]
struct FreedPurge<'a> {
    modifier: &'a DeclaredName,
}

impl DroneImport {
    /// The distance from its guard's point within which a slave settles, `CLOSE_ENOUGH`.
    const SETTLE: i64 = 15;

    /// How near a slave comes to its master to repair it, between their bodies on the ground,
    /// as `doRepairLogic` welds within 12 of its master's bounding sphere.
    const REPAIR_REACH: i64 = 12;

    /// The frames between a slave's looks, `SLAVED_UPDATE_RATE`, a quarter of a second's 30.
    const PERIOD_FRAMES: u64 = 7;

    /// Plans the unit type of each drone an object of a type of `names` makes by an upgrade, as
    /// the minefields plan their mines, so the upgrade's start names a type. A drone that gives
    /// no unit type is no type, and its upgrade drops as it converts. An error for a type's name
    /// another object took.
    pub(crate) fn plan<'r>(
        rules: &'r ZeroHourRules,
        names: &mut ProductionNames<'r>,
    ) -> Result<(), ZeroHourError> {
        let typed = names.typed_objects();
        let modules = typed.iter().flat_map(|typed| typed.object.upgrades());
        let drones = modules.filter_map(|module| Self::drone(module, rules));
        for drone in drones {
            if let Ok(planned) = PlannedType::of(drone, rules) {
                names.admit(planned).map_err(NameError::from)?;
            }
        }
        Ok(())
    }

    /// The drone `module` makes: the one object its `ObjectCreationUpgrade`'s list makes, where
    /// its object stands, of a `SlavedUpdate`, as `ObjectCreationList`'s nugget enslaves what it
    /// makes to its source; none for another module.
    pub(crate) fn drone<'r>(
        module: &IniUpgradeModule,
        rules: &'r ZeroHourRules,
    ) -> Option<&'r IniObject> {
        let UpgradeEffect::ObjectCreation { list: Some(list) } = &module.effect else {
            return None;
        };
        let nuggets = rules.creation_lists.lists().get(list)?;
        let [CreationNugget::Objects(creation)] = nuggets.as_slice() else {
            return None;
        };
        let [name] = creation.names.as_slice() else {
            return None;
        };
        if creation.count != 1 || creation.inside {
            return None;
        }
        rules
            .objects
            .named(name)
            .filter(|drone| drone.slaved().is_some())
    }

    /// The table of the start action of an upgrade that makes the drone of the type `name`: at
    /// the unit it starts on, the drone, tied to that unit to die with it (09-zero-hour.md, A
    /// drone is its upgrade's spawn); `NoSlave` for a drone of no type of `types`.
    pub(crate) fn start(
        name: &TypeName,
        types: &ProjectileNames<'_>,
    ) -> Result<TomlTable, UpgradeDropCause> {
        if !types.has(name) {
            return Err(UpgradeDropCause::NoSlave);
        }
        let keys = ActionKeys::new(Targeting::Unit(vec![FilterData::all()]));
        let mut table = keys.table(&StartActionData {});
        let launch = DroneLaunch {
            spawn: DroneLaunchSpawn {
                unit_type: name.declared(),
                tethered: Tether::Dies,
            },
        };
        table.insert("on_resolve".to_owned(), TomlValue::of(&[launch]));
        Ok(table)
    }

    /// Converts the slaves and the upgrade deaths of the types of `names`, the objects of
    /// `rules`: each type's follow and repair, and its death actions after those it holds, in the
    /// additions of `stores`, each upgrade a death frees given the mode as a modifier; what it
    /// drops goes to the losses. An error for an action's name past the bytes a name holds, and
    /// for a modifier's name another stage gave.
    pub(crate) fn convert(
        rules: &ZeroHourRules,
        names: &ProjectileNames<'_>,
        stores: &mut Stores,
    ) -> Result<Self, ZeroHourError> {
        let mut import = Self::default();
        for NamedType {
            name,
            object,
            imported,
        } in names.types()
        {
            if imported.is_projectile() {
                continue;
            }
            if let Some(slaved) = object.slaved() {
                let repairs = stores
                    .additions
                    .get(name)
                    .is_some_and(|added| added.repair.is_some());
                match Self::follow(slaved, repairs) {
                    Ok(None) => {}
                    Ok(Some(SlaveFollow { follow, repair })) => {
                        let added = stores.additions.type_mut(name);
                        added.follow = Some(follow);
                        if repair.is_some() {
                            added.repair = repair;
                        }
                    }
                    Err(cause) => stores.losses.drop(Dropped::of(&object.name, cause)),
                }
            }
            for (at, module) in object.upgrade_dies().iter().enumerate() {
                let upgrade = match Self::released(module, rules) {
                    Ok(upgrade) => upgrade,
                    Err(cause) => {
                        stores.losses.drop(Dropped::of(&object.name, cause));
                        continue;
                    }
                };
                let nothing = ImportedModifier::default();
                (stores.modifiers).insert(ModifierSource::Upgrade, upgrade.clone(), nothing)?;
                let suffix = if at == 0 {
                    "release".to_owned()
                } else {
                    format!("release_{}", at + 1)
                };
                let id = ImportName::object(object).suffixed(&suffix)?;
                import
                    .deaths
                    .insert(id.clone(), Self::release(module.deaths, &upgrade));
                stores.additions.type_mut(name).deaths.push(id);
            }
        }
        Ok(import)
    }

    /// The follow of `slaved`, and its repair when it repairs, of an object that `repairs`
    /// already or not; none for a slave of no range and no repair, which follows nothing, as the
    /// Stinger Site's soldiers; why the import drops it (09-zero-hour.md, A `SlavedUpdate`
    /// is a follow).
    fn follow(slaved: &IniSlaved, repairs: bool) -> Result<Option<SlaveFollow>, SlaveDropCause> {
        let IniSlaved {
            guard,
            guard_wander: _,
            attack,
            attack_wander,
            scout,
            scout_wander,
            repair_rate,
            repair_below,
        } = *slaved;
        let mends = repair_rate > 0.0;
        if guard == 0 {
            return if attack == 0 && scout == 0 && !mends {
                Ok(None)
            } else {
                Err(SlaveDropCause::NoGuard)
            };
        }
        let distance =
            |value: i32| Distance::new(Num::int(i64::from(value))).ok_or(SlaveDropCause::BadNumber);
        let reach = |range: i32, wander: i32| {
            Ok(match range {
                0 => None,
                _ => Some(FollowReachData {
                    range: distance(range)?,
                    wander: distance(wander)?,
                }),
            })
        };
        let (mend, repair) = if mends {
            if repairs {
                return Err(SlaveDropCause::Repairs);
            }
            let amount = game_float::to_num(repair_rate).map_err(|_| SlaveDropCause::BadNumber)?;
            let repair = RepairData {
                share: None,
                amount: Some(amount),
                targets: vec![FilterData {
                    relations: RelationSet::Allies,
                    tags: Vec::new(),
                }],
                reach: Distance::new(Num::int(Self::REPAIR_REACH)).expect("a reach above 0"),
                idle: None,
            };
            (
                Some(FollowMendData {
                    below: Self::below(repair_below),
                }),
                Some(repair),
            )
        } else {
            (None, None)
        };
        let follow = FollowData {
            period_ms: u32::try_from(game_time::frames_ms(Self::PERIOD_FRAMES))
                .expect("a quarter of a second"),
            guard: FollowGuardData {
                range: distance(guard)?,
                settle: Distance::new(Num::int(Self::SETTLE)).expect("a settle above 0"),
            },
            attack: reach(attack, attack_wander)?,
            scout: reach(scout, scout_wander)?,
            mend,
        };
        Ok(Some(SlaveFollow { follow, repair }))
    }

    /// The share of its most life below which a slave mends its master first, of the whole
    /// percentage `percent` at or below which `SlavedUpdate::update` repairs first: `(percent +
    /// 1) / 100`, as it truncates the share of health to a whole percentage before it compares,
    /// none below 0 and the whole above 99 (09-zero-hour.md, A `SlavedUpdate` is a follow).
    fn below(percent: i32) -> Share {
        let percent = (i64::from(percent) + 1).clamp(0, 100);
        let parts = u32::try_from(percent * 10_000_000).expect("a share of at most 10⁹");
        Share::billionths(parts).expect("a share of at most the whole")
    }

    /// The modifier of the upgrade `module` frees as its object dies; why the import drops it.
    fn released(
        module: &IniUpgradeDie,
        rules: &ZeroHourRules,
    ) -> Result<DeclaredName, SlaveDropCause> {
        if module.filtered {
            return Err(SlaveDropCause::Filtered);
        }
        if module.deaths.is_empty() {
            return Err(SlaveDropCause::NoDeath);
        }
        let upgrade = module.upgrade.as_deref();
        let upgrade = upgrade
            .filter(|&upgrade| rules.upgrades.get(upgrade).is_some())
            .ok_or(SlaveDropCause::NoUpgrade)?;
        ImportName::latin(upgrade)
            .declared()
            .map_err(|_| SlaveDropCause::NoUpgrade)
    }

    /// The table of the death action of `deaths`' kinds, none for every death, that purges
    /// `upgrade` from its unit's maker, as `UpgradeDie::onDie` removes its upgrade from its
    /// producer (09-zero-hour.md, A drone's death frees its upgrade).
    fn release(deaths: DeathTypes, upgrade: &DeclaredName) -> TomlTable {
        let deaths = if deaths == DeathTypes::ALL {
            Vec::new()
        } else {
            deaths.iter().map(DeathType::kind).collect()
        };
        let mut table = ActionKeys::new(Targeting::None).table(&DeathActionData { deaths });
        let release = Freed {
            purge: FreedPurge { modifier: upgrade },
            to: "maker",
        };
        table.insert("on_resolve".to_owned(), TomlValue::of(&[release]));
        table
    }
}

/// A slave converted: its type's follow, and its repair when it repairs.
#[derive(Debug)]
struct SlaveFollow {
    follow: FollowData,
    repair: Option<RepairData>,
}

#[cfg(test)]
mod tests;
