use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_math::{Distance, Num, Rounding};
use campfire_production::{DockData, FramePoint, RepairData, RepairIdleData};
use campfire_stats::{HeldSources, UpgradeData};
use campfire_values::{FilterData, Number, RelationSet, Stat, TagFilterData};

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::geometry::GeometryShape;
use crate::zero_hour::format::ini::object_ini::ini_auto_heal::IniAutoHeal;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_repair::IniRepair;
use crate::zero_hour::format::ini::object_ini::ini_repair_dock::IniRepairDock;
use crate::zero_hour::format::ini::object_ini::ini_supply::SelfHeal;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::{
    IniUpgradeModule, UpgradeEffect,
};
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::heal_drop_cause::HealDropCause;
use crate::zero_hour::modifiers::imported_modifier::{ImportedAura, ImportedModifier};
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::production_import::exit_points;
use crate::zero_hour::stages::supply_import::DOCK_RANGE;
use crate::zero_hour::types::import_names::{NamedType, ProjectileNames};
use crate::zero_hour::types::stores::Stores;

/// Zero Hour's heals over time (09-zero-hour.md, The import converts every heal of a unit;
/// 04-capabilities/stats.md, A heal over time is regen): a building's `BaseRegenerateUpdate`, an
/// upgrade of no trigger, while the unit is no site and not struck, of `GameData.ini`'s share a
/// second, and the struck modifier of its `BaseRegenDelay`, which the mode's combat names; and each
/// `AutoHealBehavior` that heals for a time, an entry of its triggers, or of none for one that
/// starts active, of the heal of its own amount a second, or of an aura of the heal on the allies
/// of its kinds within its radius; each dozer's and worker's repair; and each repair dock. A heal
/// holds from one source, as `attemptHealingFromSoleBenefactor` takes one healer. A single burst is
/// the special power's, which its own stage converts; what it drops goes to the losses.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct HealImport {
    /// The modifier a damage gives the unit it takes life of, none of a mode whose buildings do
    /// not regenerate.
    pub(crate) struck: Option<DeclaredName>,
}

/// A heal module converted: its type's entry, the modifiers it gives the mode by their names,
/// the upgrades its triggers and its conflicts name, and the struck modifier of its start delay,
/// its type's.
#[derive(Debug)]
struct ConvertedHeal {
    entry: UpgradeData,
    modifiers: Vec<(DeclaredName, ImportedModifier)>,
    upgrades: Vec<DeclaredName>,
    struck: Option<DeclaredName>,
}

impl HealImport {
    /// Converts the heals of the types of `names`, the objects of `rules`, each type's entries
    /// given it, after those it holds, in the additions of `stores` and each modifier in its
    /// modifiers. An error for a base regeneration of a number no `Num` holds, and for a
    /// modifier's name another stage gave.
    pub(crate) fn convert(
        rules: &ZeroHourRules,
        names: &ProjectileNames<'_>,
        stores: &mut Stores,
    ) -> Result<Self, ZeroHourError> {
        let game = &rules.game_data;
        let base = (game.base_regen_share > 0.0)
            .then(|| Self::base(game.base_regen_share, game.base_regen_ms, &rules.names))
            .transpose()?;
        let mut regenerated = false;
        for NamedType {
            name,
            object,
            imported,
        } in names.types()
        {
            if imported.is_projectile() {
                continue;
            }
            let mut entries = Vec::new();
            if let Some(base) = base.as_ref().filter(|_| object.regenerates()) {
                regenerated = true;
                entries.push(base.entry.clone());
            }
            // A mine that regrows until its maker goes stops its first heal for good as it does
            // (04-capabilities/combat.md, A mine regrows while its maker stands).
            let stops = object
                .minefield()
                .is_some_and(|field| field.regenerates && field.stops_regen);
            let first = object.auto_heals().next().map(|(module, _)| module);
            let self_heal = object.supply().crippling.map(Self::self_heal);
            let self_heal = match self_heal.transpose() {
                Ok(self_heal) => self_heal,
                Err(cause) => {
                    stores.losses.drop(Dropped::of(&object.name, cause));
                    None
                }
            };
            let self_heal = self_heal.map(|heal| {
                let start = HealDropCause::SelfHealStart;
                stores.losses.drop(Dropped::of(&object.name, start));
                let module = IniUpgradeModule {
                    effect: UpgradeEffect::AutoHeal(heal.clone()),
                    triggers: Vec::new(),
                    conflicts: Vec::new(),
                    removes: Vec::new(),
                    all: false,
                };
                (module, heal)
            });
            let self_heal = self_heal.as_ref().map(|(module, heal)| (module, heal));
            let heals = object.auto_heals().filter(|(_, heal)| !heal.single_burst);
            for (at, (module, heal)) in heals.chain(self_heal).enumerate() {
                let stopped = stops && first.is_some_and(|first| std::ptr::eq(first, module));
                let when = stopped.then_some(&rules.names.unorphaned);
                let own = stores
                    .additions
                    .get(name)
                    .and_then(|added| added.struck.as_ref());
                let converted = Self::heal(rules, name, at, (module, heal), when);
                let converted = converted.and_then(|converted| match (&converted.struck, own) {
                    (Some(struck), Some(own)) if struck != own => Err(HealDropCause::StartDelays),
                    _ => Ok(converted),
                });
                match converted {
                    Ok(ConvertedHeal {
                        entry,
                        modifiers,
                        upgrades,
                        struck,
                    }) => {
                        if struck.is_some() {
                            stores.additions.type_mut(name).struck = struck;
                        }
                        for (modifier, given) in modifiers {
                            (stores.modifiers).insert(ModifierSource::Heal, modifier, given)?;
                        }
                        for upgrade in upgrades {
                            let nothing = ImportedModifier::default();
                            (stores.modifiers).insert(ModifierSource::Upgrade, upgrade, nothing)?;
                        }
                        entries.push(entry);
                    }
                    Err(cause) => stores.losses.drop(Dropped::of(&object.name, cause)),
                }
            }
            // A hole heals a share of its most life a second (09-zero-hour.md, A hole heals
            // itself).
            if let Some(rebuild) = object.rebuild_hole() {
                match Self::hole_regen(rebuild.regen_share, name, &rules.names) {
                    Ok(ConvertedHeal {
                        entry, modifiers, ..
                    }) => {
                        for (modifier, given) in modifiers {
                            (stores.modifiers).insert(ModifierSource::Heal, modifier, given)?;
                        }
                        entries.push(entry);
                    }
                    Err(cause) => stores.losses.drop(Dropped::of(&object.name, cause)),
                }
            }
            if !entries.is_empty() {
                stores
                    .additions
                    .type_mut(name)
                    .upgrades_mut()
                    .extend(entries);
            }
            if let Some(repair) = object.repair() {
                match Self::repair(repair, &rules.names) {
                    Ok(repair) => stores.additions.type_mut(name).repair = Some(repair),
                    Err(cause) => stores.losses.drop(Dropped::of(&object.name, cause)),
                }
            }
            if let Some(dock) = object.repair_dock() {
                let bone = stores.additions.get(name).and_then(|added| added.dock);
                let point = bone
                    .map(|bone| Self::outside(bone, object))
                    .and_then(exit_points::frame);
                match Self::repair_dock(dock, point, &rules.names) {
                    Ok(dock) => stores.additions.type_mut(name).repair_dock = Some(dock),
                    Err(cause) => stores.losses.drop(Dropped::of(&object.name, cause)),
                }
            }
        }
        let Some(base) = base.filter(|_| regenerated) else {
            return Ok(Self { struck: None });
        };
        for (modifier, given) in base.modifiers {
            (stores.modifiers).insert(ModifierSource::Heal, modifier, given)?;
        }
        Ok(Self {
            struck: Some(rules.names.struck.clone()),
        })
    }

    /// The heal of a `SupplyWarehouseCripplingBehavior`, `heal`, as the `AutoHealBehavior` it is:
    /// its amount each of its delay, on from its start, from its suppression after its last
    /// damage, as `SupplyWarehouseCripplingBehavior::update` heals its object till whole once its
    /// suppression passes (09-zero-hour.md, A warehouse heals itself); `BadNumber` for an amount
    /// of no whole number.
    fn self_heal(heal: SelfHeal) -> Result<IniAutoHeal, HealDropCause> {
        let amount = heal.amount;
        let whole = amount.fract() == 0.0 && amount.abs() <= 1e9;
        if !whole {
            return Err(HealDropCause::BadNumber);
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a whole number of at most a billion, which an `i32` holds"
        )]
        let amount = amount as i32;
        Ok(IniAutoHeal {
            amount,
            delay_ms: heal.delay_ms,
            start_delay_ms: heal.suppression_ms,
            starts_active: true,
            ..IniAutoHeal::default()
        })
    }

    /// The heal of a `RebuildHoleBehavior` of the type `name`, `share` of its most life a second,
    /// as `RebuildHoleBehavior::update` heals its hole each frame: its entry, of no trigger and no
    /// test, and its modifier, `regen_<name>`, of the regeneration's share; `BadNumber` for a share
    /// no `Num` holds, and `LongName` for a modifier's name past the bytes a declared name holds.
    fn hole_regen(
        share: f32,
        name: &TypeName,
        names: &RulesNames,
    ) -> Result<ConvertedHeal, HealDropCause> {
        let share = game_float::to_num(share).map_err(|_| HealDropCause::BadNumber)?;
        let id = name.id("regen").map_err(|_| HealDropCause::LongName)?;
        let heal =
            ImportedModifier::adding([(names.life_regen_share.clone(), Number::from(share))]);
        Ok(ConvertedHeal {
            entry: UpgradeData {
                triggers: Vec::new(),
                all: false,
                sources: NonZeroU32::MIN,
                conflicts: Vec::new(),
                when: None,
                below: None,
                stays: false,
                modifier: id.clone(),
            },
            modifiers: vec![(id, heal)],
            upgrades: Vec::new(),
            struck: None,
        })
    }

    /// The base regeneration of `share` a second after `delay_ms` with no damage: its entry,
    /// while built and not struck, and its modifiers, the heal and the struck modifier of the
    /// game's frames of `delay_ms`; an error for a share or a delay no number holds.
    fn base(share: f32, delay_ms: f32, names: &RulesNames) -> Result<ConvertedHeal, ZeroHourError> {
        let share = game_float::to_num(share).map_err(|_| ZeroHourError::BaseRegen)?;
        let delay = game_time::of_duration(delay_ms).map_err(|_| ZeroHourError::BaseRegen)?;
        let heal =
            ImportedModifier::adding([(names.life_regen_share.clone(), Number::from(share))]);
        let struck = ImportedModifier {
            duration_ms: Some(Number::from(
                i64::try_from(delay).map_err(|_| ZeroHourError::BaseRegen)?,
            )),
            ..ImportedModifier::default()
        };
        Ok(ConvertedHeal {
            entry: UpgradeData {
                triggers: Vec::new(),
                all: false,
                sources: NonZeroU32::MIN,
                conflicts: vec![names.struck.clone()],
                when: Some(names.built.clone()),
                below: None,
                stays: false,
                modifier: names.base_regen.clone(),
            },
            modifiers: vec![
                (names.base_regen.clone(), heal),
                (names.struck.clone(), struck),
            ],
            upgrades: Vec::new(),
            struck: None,
        })
    }

    /// The `repair` of a dozer or a worker (04-capabilities/production.md, Repair is a builder's
    /// own): its share a second of its target's most life, of the structures of a team its own does
    /// not regard as an enemy, as `ActionManager::canRepairObject` takes them, within the dock
    /// range a dozer builds from, and, for a range above 0, its idle search, of its own player's
    /// within that range, from the end of the first frame past its `BoredTime`, as
    /// `DozerPrimaryIdleState` waits (04-capabilities/production.md, An idle builder repairs); why
    /// the import drops it.
    fn repair(repair: &IniRepair, names: &RulesNames) -> Result<RepairData, HealDropCause> {
        let share = game_float::to_share(repair.share).ok_or(HealDropCause::BadNumber)?;
        let range = game_float::to_num(repair.bored_range)
            .ok()
            .and_then(Distance::new)
            .ok_or(HealDropCause::BadNumber)?;
        let idle = if range == Distance::ZERO {
            None
        } else {
            let ms = game_time::of_wait(repair.bored_ms).map_err(|_| HealDropCause::BadNumber)?;
            let ms = u32::try_from(ms).map_err(|_| HealDropCause::BadNumber)?;
            Some(RepairIdleData { ms, range })
        };
        Ok(RepairData {
            share: Some(share),
            amount: None,
            targets: vec![
                names.allied_structures.clone(),
                names.neutral_structures.clone(),
            ],
            reach: Distance::new(DOCK_RANGE).expect("the dock range is no distance below 0"),
            idle,
        })
    }

    /// The `dock` of a repair dock (04-capabilities/production.md, A dock mends one unit at a
    /// time): of the vehicles of a team its own regards as an ally but aircraft, as
    /// `ActionManager::canGetRepairedAt` takes them, an airfield taking aircraft, within the dock
    /// range a dozer builds from of `point`, its model's `DockAction`, or of its body for none,
    /// healing a docker over its `TimeForFullHeal`, the game's real time to the nearest
    /// millisecond, or over 1 ms for a time below half of one, which heals it whole in a tick, as
    /// the game's 0 frames heal it whole at once; why the import drops it.
    fn repair_dock(
        dock: &IniRepairDock,
        point: Option<FramePoint>,
        names: &RulesNames,
    ) -> Result<DockData, HealDropCause> {
        let ms = dock.full_heal_ms.round();
        // Below 2³², the least count past a u32, as the f32 next below it is a u32's.
        if !(0.0..4_294_967_296.0).contains(&f64::from(ms)) {
            return Err(HealDropCause::BadNumber);
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole count of milliseconds from 0 within a u32"
        )]
        let ms = NonZeroU32::new(ms as u32).unwrap_or(NonZeroU32::MIN);
        Ok(DockData {
            filter: names.allied_ground_vehicles.clone(),
            ms,
            reach: Distance::new(DOCK_RANGE).expect("the dock range is no distance below 0"),
            point,
        })
    }

    /// The point of `object`'s frame, the game's axes, where a unit docks for `bone`: `bone`, or
    /// the nearest point of the edge of the body the import gives a structure when it lies
    /// inside it, as no walker passes a static body where Zero Hour's docker drives into its dock
    /// (09-zero-hour.md, A dock's point is on its body's edge).
    #[expect(
        clippy::imprecise_flops,
        reason = "`hypot` is the platform's, and `sqrt` rounds alike on every platform"
    )]
    fn outside(bone: [f32; 2], object: &IniObject) -> [f32; 2] {
        let geometry = object.geometry();
        if !object.is_structure() || geometry.small {
            return bone;
        }
        let [x, y] = bone;
        match geometry.shape {
            GeometryShape::Box => {
                let slack = [geometry.major - x.abs(), geometry.minor - y.abs()];
                match slack {
                    [along_x, along_y] if along_x <= 0.0 || along_y <= 0.0 => bone,
                    [along_x, along_y] if along_x <= along_y => [geometry.major.copysign(x), y],
                    _ => [x, geometry.minor.copysign(y)],
                }
            }
            GeometryShape::Sphere | GeometryShape::Cylinder => {
                let radius = geometry.major;
                let length = (x * x + y * y).sqrt();
                if length >= radius {
                    bone
                } else if length == 0.0 {
                    [radius, 0.0]
                } else {
                    [x * radius / length, y * radius / length]
                }
            }
        }
    }

    /// The heal `heal` of `module`, the `at`th of the type of `name` that is no single burst:
    /// its entry, of its triggers and its conflicts, of no trigger for one that starts active,
    /// held while its unit passes `when`, and its modifiers: for one of its whole player, its
    /// modifier, named of its type, that gives its player the heal of its amount over its delay's
    /// frames a second on the units of its kind but those of its forbidden kinds, from each
    /// healer, as `attemptHealing` takes no sole benefactor (09-zero-hour.md, The whole player's
    /// heal is a given modifier); else its heal, held from one source, named of the two, and for a
    /// radius above 0 its aura on the allies of its kind, within it, but those of its forbidden
    /// kinds, and but itself when it skips itself, named of its type; and for a start delay of no
    /// radius, the
    /// struck modifier `struck_<ms>` of that time, its type's, which it conflicts with, as
    /// `AutoHealBehavior::onDamage` sleeps it after each damage and ignores the delay of a radius
    /// (04-capabilities/combat.md, A type may hold its own struck modifier); why the import drops
    /// it.
    fn heal(
        rules: &ZeroHourRules,
        name: &TypeName,
        at: usize,
        (module, heal): (&IniUpgradeModule, &IniAutoHeal),
        when: Option<&TagFilterData>,
    ) -> Result<ConvertedHeal, HealDropCause> {
        let names = &rules.names;
        if module.triggers.is_empty() && !heal.starts_active {
            return Err(HealDropCause::Inactive);
        }
        let known = |name: &String| rules.upgrades.get(name).is_some();
        if !module.triggers.iter().all(known) {
            return Err(HealDropCause::NoUpgrade);
        }
        let declared = |name: &String| {
            ImportName::latin(name)
                .declared()
                .map_err(|_| HealDropCause::LongName)
        };
        let triggers = (module.triggers.iter())
            .map(declared)
            .collect::<Result<Vec<_>, _>>()?;
        let conflicts = (module.conflicts.iter().filter(|name| known(name)))
            .map(declared)
            .collect::<Result<Vec<_>, _>>()?;
        let delay_ms = game_time::of_duration(heal.delay_ms)
            .ok()
            .and_then(|ms| i64::try_from(ms).ok())
            .filter(|&ms| ms > 0)
            .ok_or(HealDropCause::BadNumber)?;
        let amount = i64::from(heal.amount);
        let per_second = Num::from_int(amount)
            .filter(|_| amount > 0)
            .and_then(|amount| amount.checked_mul_div_int(1000, delay_ms, Rounding::NearestEven))
            .ok_or(HealDropCause::BadNumber)?;
        let heal_name = || {
            ImportName::of(format!("heal_{amount}_per_{delay_ms}").as_bytes())
                .declared()
                .map_err(|_| HealDropCause::LongName)
        };
        let regen = [(names.life_regen.clone(), Number::from(per_second))];
        let mut modifiers = Vec::new();
        let type_heal = |suffix: &str| {
            ImportName::of(name.declared().as_str().as_bytes())
                .suffixed(&format!("heal_{}{suffix}", at + 1))
                .map_err(|_| HealDropCause::LongName)
        };
        let modifier = if heal.whole_player {
            let affects = Self::affects(heal.kinds, heal.forbidden, names)?;
            let (giver, given) = (type_heal("")?, type_heal("_player")?);
            let healing = ImportedModifier {
                affects: Some(affects),
                ..ImportedModifier::adding(regen)
            };
            let giving = ImportedModifier {
                player: Some(given.clone()),
                ..ImportedModifier::default()
            };
            modifiers.extend([(given, healing), (giver.clone(), giving)]);
            giver
        } else if heal.radius > 0.0 {
            let radius = game_float::to_num(heal.radius).map_err(|_| HealDropCause::BadNumber)?;
            let affects = Self::affects(heal.kinds, heal.forbidden, names)?;
            let aura_name = type_heal("")?;
            let heal_name = heal_name()?;
            let aura = ImportedModifier {
                aura: Some(ImportedAura {
                    radius: Number::from(radius),
                    affects,
                    spares_source: heal.skips_self,
                    modifier: heal_name.clone(),
                }),
                ..ImportedModifier::default()
            };
            modifiers.push((heal_name, Self::healing(regen)));
            modifiers.push((aura_name.clone(), aura));
            aura_name
        } else {
            let heal_name = heal_name()?;
            modifiers.push((heal_name.clone(), Self::healing(regen)));
            heal_name
        };
        let upgrades = triggers.iter().chain(&conflicts).cloned().collect();
        let struck = if heal.start_delay_ms > 0.0 && heal.radius <= 0.0 {
            let ms = game_time::of_duration(heal.start_delay_ms)
                .ok()
                .and_then(|ms| i64::try_from(ms).ok())
                .ok_or(HealDropCause::BadNumber)?;
            let struck = ImportName::of(format!("struck_{ms}").as_bytes())
                .declared()
                .map_err(|_| HealDropCause::LongName)?;
            let held = ImportedModifier {
                duration_ms: Some(Number::from(ms)),
                ..ImportedModifier::default()
            };
            modifiers.push((struck.clone(), held));
            Some(struck)
        } else {
            None
        };
        Ok(ConvertedHeal {
            entry: UpgradeData {
                triggers,
                all: module.all,
                sources: NonZeroU32::MIN,
                conflicts: conflicts.into_iter().chain(struck.clone()).collect(),
                when: when.cloned(),
                below: None,
                stays: false,
                modifier,
            },
            modifiers,
            upgrades,
            struck,
        })
    }

    /// The heal of `regen`, held from one source, as `attemptHealingFromSoleBenefactor` takes one
    /// healer.
    fn healing(regen: [(Stat, Number); 1]) -> ImportedModifier {
        ImportedModifier {
            held_sources: Some(HeldSources::One),
            ..ImportedModifier::adding(regen)
        }
    }

    /// The allies of the one kind of `kinds` and none of `forbidden`, by the tags of `names`;
    /// `Kinds` for a mask of a kind the import does not read or of no tag, or of other than one
    /// kind, which a filter of tags cannot take alike.
    fn affects(
        kinds: KindMask,
        forbidden: KindMask,
        names: &RulesNames,
    ) -> Result<FilterData, HealDropCause> {
        let taken = names.mask_tags(kinds, false).ok_or(HealDropCause::Kinds)?;
        let refused = names
            .mask_tags(forbidden, true)
            .ok_or(HealDropCause::Kinds)?;
        let [taken] = &*taken else {
            return Err(HealDropCause::Kinds);
        };
        Ok(FilterData {
            relations: RelationSet::Allies,
            tags: [taken.clone()].into_iter().chain(refused).collect(),
        })
    }
}

#[cfg(test)]
mod tests;
