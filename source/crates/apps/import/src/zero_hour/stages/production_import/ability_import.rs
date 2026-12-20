use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use campfire_actions::{ActionRange, Targeting};
use campfire_common::DeclaredName;
use campfire_interaction::UseData;
use campfire_math::Distance;
use campfire_projectiles::FallDrag;
use campfire_units::{Stick, Tether};
use campfire_values::{FilterData, FilterTag, RelationSet, TagFilterData};

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::command_button_ini::CommandButton;
use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::object_ini::ini_convert::ConvertKind;
use crate::zero_hour::format::ini::object_ini::ini_sabotage::{IniSabotage, SabotageKind};
use crate::zero_hour::format::ini::object_ini::ini_special_ability::IniSpecialAbility;
use crate::zero_hour::format::ini::object_ini::object_kinds::ObjectKind;
use crate::zero_hour::format::ini::object_ini::set_condition::{SetCondition, SetKind};
use crate::zero_hour::format::ini::special_power_ini::SpecialPowerKind;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::CombatImport;
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::stages::production_import::ability_cast::{
    AbilityCast, AbilityEffect, AbilityKind, EffectCase, Persistence, Spending,
};
use crate::zero_hour::stages::production_import::power_import::MadePower;
use crate::zero_hour::stages::production_import::power_strike::StrikeDrop;
use crate::zero_hour::stages::production_import::{
    ImportedAction, MadeSection, NamedButton, ProductionImport, action_message,
};
use crate::zero_hour::stages::supply_import::DOCK_RANGE;
use crate::zero_hour::types::additions::Additions;
use crate::zero_hour::types::import_names::{NamedObject, PlannedType};
use crate::zero_hour::types::import_team::ImportTeam;
use crate::zero_hour::types::needed_upgrades::NeededUpgrades;

/// The special abilities production converts to casts of their units, each action made once, and
/// whether one of them hacks, whose modifier it gives the mode as the walk ends.
#[derive(Debug, Default)]
pub(crate) struct AbilityImport {
    /// The casts made, by their ids.
    made: BTreeSet<DeclaredName>,
    hacks: bool,
    /// Whether a cast it made, or a neutron blast, leaves a vehicle unmanned, which infantry then
    /// crews.
    unmans: bool,
    /// Whether a cast it made makes a car bomb, whose modifier the mode then holds.
    car_bombs: bool,
    /// Whether a cast it made hijacks a vehicle, whose modifier the mode then holds.
    hijacks: bool,
    /// The weapon slots its laser locks lock.
    locks: BTreeSet<WeaponSlot>,
}

/// A special power's button whose producer runs its power by a `SpecialAbilityUpdate`: the
/// power's name and the producer's module of it.
#[derive(Debug, Clone, Copy)]
pub(super) struct AbilityAt<'r> {
    pub(super) power: &'r str,
    pub(super) module: &'r IniSpecialAbility,
}

impl AbilityImport {
    /// Converts the special power button `named` of the set of `producer`, whose module of its
    /// power is `at`'s, to a cast of the producer, made once for each producer
    /// (09-zero-hour.md, A special ability is a cast): of the effect of its power's
    /// `Enum`, and, under `NEED_UPGRADE`, of the tag of `needed` its producer holds while it or
    /// its player holds the upgrade (09-zero-hour.md, A button needs its upgrade by a tag); its
    /// action, unless it drops the button.
    pub(super) fn ability<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
        at: AbilityAt<'_>,
    ) -> Option<MadePower<'r>> {
        let made = self.convert(cx, needed, producer, named, at);
        made.map_err(|cause| cx.stores.losses.drop(Dropped::of(named.name, cause)))
            .ok()
    }

    /// What the ability `at` makes, or why it drops the button.
    fn convert<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
        at: AbilityAt<'_>,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let (rules, module) = (cx.rules, at.module);
        let names = &rules.names;
        let power = rules.powers.named(at.power);
        let power = power.ok_or(PowerDropCause::NoPower)?;
        let ms = |ms| game_time::of_ms(ms).map_err(|_| PowerDropCause::AbilityNumber);
        let hack = || -> Result<AbilityEffect, PowerDropCause> {
            Ok(AbilityEffect::Hack {
                modifier: names.hacked.clone(),
                duration_ms: ms(module.effect_ms)?,
            })
        };
        let (kind, targets, effect) = match power.kind {
            SpecialPowerKind::CaptureBuilding => {
                let capture = AbilityEffect::Capture {
                    team: None,
                    modifier: None,
                };
                ("capture", names.captured.to_vec(), capture)
            }
            SpecialPowerKind::DisableBuilding => {
                ("hack_building", names.hacked_structures.to_vec(), hack()?)
            }
            SpecialPowerKind::DisableVehicle => {
                ("hack_vehicle", vec![names.hacked_vehicles.clone()], hack()?)
            }
            SpecialPowerKind::StealCash => {
                let amount = u32::try_from(module.effect_value);
                let amount = amount.map_err(|_| PowerDropCause::AbilityNumber)?;
                let resource = names.money.clone();
                let steal = AbilityEffect::Steal { resource, amount };
                ("steal_cash", vec![names.robbed.clone()], steal)
            }
            SpecialPowerKind::LaserLock => {
                let slot = CombatImport::fired_lock(producer.object, rules);
                let slot = slot.ok_or(PowerDropCause::LaserLock)?;
                self.locks.insert(slot);
                let modifier = names.weapon_lock(slot).clone();
                let attack = AbilityEffect::Attack { modifier };
                ("laser_lock", vec![names.laser_locked.clone()], attack)
            }
            SpecialPowerKind::RemoteCharges => {
                let kind = ChargeKind::Remote;
                return self.charge(cx, needed, producer, named, at, kind, power.reload_ms);
            }
            SpecialPowerKind::TimedCharges => {
                let kind = ChargeKind::Timed;
                return self.charge(cx, needed, producer, named, at, kind, power.reload_ms);
            }
            SpecialPowerKind::TankHunterTnt => {
                let kind = ChargeKind::Tnt;
                return self.charge(cx, needed, producer, named, at, kind, power.reload_ms);
            }
            SpecialPowerKind::BoobyTrap => {
                let kind = ChargeKind::BoobyTrap;
                return self.charge(cx, needed, producer, named, at, kind, power.reload_ms);
            }
            SpecialPowerKind::DisguiseAsVehicle => {
                let disguise = AbilityEffect::Disguise {
                    reveal_range: Self::reveal_range(producer)?,
                };
                ("disguise", vec![names.disguised.clone()], disguise)
            }
            SpecialPowerKind::HelixNapalmBomb => {
                return self.bomb(cx, needed, producer, named, at, power.reload_ms);
            }
            SpecialPowerKind::Other => return Err(PowerDropCause::Ability),
        };
        let mut cast = Self::cast(module, power.reload_ms, effect, Targeting::Unit(targets))?;
        // A lock's target holds until it dies or an order comes, so no persistence repeats it.
        if matches!(cast.effect, AbilityEffect::Attack { .. }) {
            cast.persists = None;
        }
        let id = producer
            .name
            .id(kind)
            .map_err(|_| PowerDropCause::LongName)?;
        let when = needed.when(&mut cx.stores.additions, &producer.name, named.button);
        let when = when.map_err(|_| PowerDropCause::LongName)?;
        if cast.persists.is_none() && module.pack_ms > 0 {
            let lost = Dropped::of(&producer.object.name, PowerDropCause::AbilityPack);
            cx.stores.losses.drop(lost);
        }
        self.hacks |= matches!(cast.effect, AbilityEffect::Hack { .. });
        Ok(self.made(rules, id, when, named, cast))
    }

    /// How near its attack target the disguise of `producer` ends, its `StealthUpdate`'s
    /// `RevealDistanceFromTarget`, none for 0, as `StealthUpdate::update` reveals only past 0; an
    /// error for a producer whose stealth does not disguise, as `disguiseAsObject` is its
    /// stealth's, or a distance below 0 (04-capabilities/vision.md, A disguise is a look and a
    /// pass).
    fn reveal_range(producer: &NamedObject<'_>) -> Result<Option<Distance>, PowerDropCause> {
        let stealth = producer
            .object
            .stealth()
            .filter(|stealth| stealth.disguises);
        let distance = stealth.ok_or(PowerDropCause::Disguise)?.reveal_distance;
        if distance == 0.0 {
            return Ok(None);
        }
        let meters = game_float::to_num(distance).ok().and_then(Distance::new);
        meters.map(Some).ok_or(PowerDropCause::Disguise)
    }

    /// The charge button `named` of `producer`, whose power of `kind`, ready again after
    /// `reload_ms`, the module `at` runs, as a cast of the producer, made once for each producer:
    /// at a target, the module's `SpecialObject` placed on a building or a vehicle of the button's
    /// relations, a Tank Hunter's on no aircraft, within the module's range after its unpack, stuck
    /// to it, tethered to the producer unless the objects outlive their owner, and dying at the end
    /// of its object's `LifetimeUpdate` when it has one, as `StickyBombUpdate` holds its object and
    /// `canDoSpecialPowerAtObject` tests its target; of none, a remote charge's detonation of each
    /// it placed, at once under `SkipPackingWithNoTarget` (04-capabilities/actions.md, A charge is
    /// a unit stuck to its target; 04-capabilities/actions.md, A timed charge is a spawn's life;
    /// 04-capabilities/actions.md, A remote charge waits for its maker). What it makes, with the
    /// object's unit type, or why it drops the button.
    #[expect(
        clippy::too_many_arguments,
        reason = "the power's two fields beside the conversion's own, which `ability` passes alike"
    )]
    fn charge<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
        at: AbilityAt<'_>,
        kind: ChargeKind,
        reload_ms: u32,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        let names = &rules.names;
        let module = at.module;
        let object = module.special_object.as_deref();
        let object = object.and_then(|name| rules.objects.named(name));
        let object = object.ok_or(PowerDropCause::Charge)?;
        let typed = cx.names.unit_type(object, rules);
        let typed = typed.map_err(|_| PowerDropCause::Charge)?;
        let unit_type = typed.name.declared().clone();
        let unit = NamedObject {
            name: typed.name.clone(),
            object: typed.object,
        };
        let ms = |ms| game_time::of_ms(ms).map_err(|_| PowerDropCause::AbilityNumber);
        let relations = named.button.options.relations();
        let (id, cast) = if relations.is_empty() {
            if kind != ChargeKind::Remote {
                return Err(PowerDropCause::Charge);
            }
            let unpack_ms = if module.skip_pack_untargeted {
                0
            } else {
                ms(module.unpack_ms)?
            };
            let cast = AbilityCast {
                targeting: Targeting::None,
                range: ActionRange::Global,
                windup_ms: unpack_ms + ms(module.prep_ms)?,
                reload_ms,
                persists: None,
                effect: AbilityEffect::Detonate { unit_type },
                withdraw: None,
                spending: Spending::Kept,
                kind: AbilityKind::Cast,
            };
            ("detonate", cast)
        } else {
            let life_ms = object.lifetime_ms().map(|[least, most]| {
                let ms = |ms| game_time::of_duration(ms).map_err(|_| PowerDropCause::AbilityNumber);
                Ok::<_, PowerDropCause>([ms(least)?, ms(most)?])
            });
            let plant = AbilityEffect::Plant {
                unit_type,
                stick: kind.stick(),
                life_ms: life_ms.transpose()?,
                tethered: (!module.objects_outlive_owner).then_some(Tether::Leaves),
            };
            let kinds = kind.targets(names);
            let targets = relations.iter().flat_map(|&relations| {
                kinds.iter().map(move |tags| FilterData {
                    relations,
                    tags: tags.clone(),
                })
            });
            let cast = Self::cast(module, reload_ms, plant, Targeting::Unit(targets.collect()))?;
            (kind.id(), cast)
        };
        let id = producer.name.id(id).map_err(|_| PowerDropCause::LongName)?;
        let when = needed.when(&mut cx.stores.additions, &producer.name, named.button);
        let when = when.map_err(|_| PowerDropCause::LongName)?;
        if module.pack_ms > 0 {
            let lost = Dropped::of(&producer.object.name, PowerDropCause::AbilityPack);
            cx.stores.losses.drop(lost);
        }
        let mut made = self.made(rules, id, when, named, cast);
        made.unit = Some(unit);
        Ok(made)
    }

    /// The bomb button `named` of `producer`, whose power, ready again after `reload_ms`, the
    /// module `at` runs, as a cast of the producer at a point within the module's range after its
    /// unpack and its preparation, made once for each producer: its delivery the module's
    /// `SpecialObject`, a projectile that falls from where the producer stands with no drag to its
    /// height death, as `createSpecialObject` places it at its unit with no airborne friction, and
    /// its death's weapon its end (09-zero-hour.md, A flier may drop a bomb). Its persistence,
    /// which drops again as the power recharges, is a loss. What it makes, or why it drops the
    /// button.
    fn bomb<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
        at: AbilityAt<'_>,
        reload_ms: u32,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        let module = at.module;
        let object = module.special_object.as_deref();
        let object = object.and_then(|name| rules.objects.named(name));
        let object = object.ok_or(PowerDropCause::Bomb)?;
        let fall = StrikeDrop::fall(object, rules, FallDrag::None)?;
        let planned = PlannedType::projectile(object, fall, rules);
        let planned = planned.map_err(|_| PowerDropCause::Bomb)?;
        let fell = cx.names.admit(planned).map_err(|_| PowerDropCause::Bomb)?;
        if !fell.imported.is_projectile() {
            return Err(PowerDropCause::Bomb);
        }
        let bomb = fell.name.declared().clone();
        let drop = AbilityEffect::Drop { bomb };
        let mut cast = Self::cast(module, reload_ms, drop, Targeting::Point)?;
        if cast.persists.take().is_some() {
            let lost = Dropped::of(&producer.object.name, PowerDropCause::BombRepeat);
            cx.stores.losses.drop(lost);
        }
        let id = producer
            .name
            .id("drop_bomb")
            .map_err(|_| PowerDropCause::LongName)?;
        let when = needed.when(&mut cx.stores.additions, &producer.name, named.button);
        let when = when.map_err(|_| PowerDropCause::LongName)?;
        Ok(self.made(rules, id, when, named, cast))
    }

    /// The power `id` of the button `named` makes of `cast`, cast while its producer's tags pass
    /// `when`, of its text by `rules`: its action the first time it is made.
    fn made<'r>(
        &mut self,
        rules: &'r ZeroHourRules,
        id: DeclaredName,
        when: Option<TagFilterData>,
        named: NamedButton<'_>,
        cast: AbilityCast,
    ) -> MadePower<'r> {
        let message = action_message(&id);
        let text = ProductionImport::text(&rules.strings, named.button, named.name);
        let action = self.made.insert(id.clone()).then(|| ImportedAction {
            keys: cast.keys(when, Some(&message)),
            made: MadeSection::Ability(cast),
        });
        MadePower {
            id,
            message,
            text,
            action,
            run_actions: BTreeMap::new(),
            sciences: Vec::new(),
            unit: None,
        }
    }

    /// The cast of `module`, its power ready again after `reload_ms`, that does `effect` at what
    /// `targeting` picks: its range its `StartAbilityRange`, everywhere for the original's of no
    /// bound, its windup its unpack and its preparation, and of a `PersistentPrepTime`, its
    /// persistence, each in the game's frames, and its unit's withdrawal of its
    /// `FleeRangeAfterCompletion`, of none at 0 (04-capabilities/control.md, A caster may withdraw
    /// from what it reached); a cause for a range or a flee below 0, a flee the original's would
    /// walk through its target, or a time below 0 or past what the game counts.
    fn cast(
        module: &IniSpecialAbility,
        reload_ms: u32,
        effect: AbilityEffect,
        targeting: Targeting,
    ) -> Result<AbilityCast, PowerDropCause> {
        let range = if module.start_range >= IniSpecialAbility::NO_RANGE {
            ActionRange::Global
        } else {
            let meters = game_float::to_num(module.start_range).ok();
            let meters = meters.and_then(Distance::new);
            ActionRange::Meters(meters.ok_or(PowerDropCause::AbilityNumber)?)
        };
        let ms = |ms| game_time::of_ms(ms).map_err(|_| PowerDropCause::AbilityNumber);
        let persists = if module.persistent_ms > 0 {
            Some(Persistence {
                tick_ms: ms(module.persistent_ms)?,
                pack_ms: ms(module.pack_ms)?,
            })
        } else {
            None
        };
        let withdraw = if module.flee_range.partial_cmp(&0.0) == Some(Ordering::Equal) {
            None
        } else {
            let meters = game_float::to_num(module.flee_range).ok();
            Some(
                meters
                    .and_then(Distance::new)
                    .ok_or(PowerDropCause::AbilityNumber)?,
            )
        };
        Ok(AbilityCast {
            targeting,
            range,
            windup_ms: ms(module.unpack_ms)? + ms(module.prep_ms)?,
            reload_ms,
            persists,
            effect,
            withdraw,
            spending: Spending::Kept,
            kind: AbilityKind::Cast,
        })
    }

    /// Converts the sabotage button `named` of the set of `producer` to a cast of the producer at
    /// an enemy building within touch, made once for each producer: the first case of its
    /// `Sabotage*CrateCollide`s, in its order, whose kind of building the target is, then the
    /// producer leaves (09-zero-hour.md, A sabotage is a cast that spends its unit);
    /// its action, unless it drops the button.
    pub(super) fn sabotage<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
    ) -> Option<MadePower<'r>> {
        let made = self.convert_sabotage(cx, needed, producer, named);
        made.map_err(|cause| cx.stores.losses.drop(Dropped::of(named.name, cause)))
            .ok()
    }

    /// What the sabotage button `named` of `producer` makes, or why it drops the button.
    fn convert_sabotage<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        let cases = Self::sabotage_cases(rules, producer.object.sabotages())?;
        if cases.is_empty() {
            return Err(PowerDropCause::Sabotage);
        }
        let leftover = producer.object.sabotages().iter().any(|sabotage| {
            matches!(
                sabotage.kind,
                SabotageKind::SupplyDropzone | SabotageKind::InternetCenter
            )
        });
        if leftover {
            let lost = Dropped::of(&producer.object.name, PowerDropCause::SabotageLeftover);
            cx.stores.losses.drop(lost);
        }
        let names = &rules.names;
        let targets = cases.iter().map(|case| {
            let mut tags = names.enemy_structures.tags.clone();
            tags.extend(case.when.filter().tags.iter().cloned());
            tags.push(FilterTag {
                name: names.constructing.clone(),
                negated: true,
            });
            FilterData {
                relations: RelationSet::Hostiles,
                tags,
            }
        });
        self.hacks |= cases
            .iter()
            .any(|case| matches!(case.effect, AbilityEffect::Hack { .. }));
        let cast = AbilityCast {
            targeting: Targeting::Unit(targets.collect()),
            range: ActionRange::meters(DOCK_RANGE),
            windup_ms: 0,
            reload_ms: 0,
            persists: None,
            effect: AbilityEffect::First(cases),
            withdraw: None,
            spending: Spending::Spent,
            kind: AbilityKind::Cast,
        };
        let id = producer.name.id("sabotage");
        let id = id.map_err(|_| PowerDropCause::LongName)?;
        let when = needed.when(&mut cx.stores.additions, &producer.name, named.button);
        let when = when.map_err(|_| PowerDropCause::LongName)?;
        Ok(self.made(rules, id, when, named, cast))
    }

    /// The cases of `sabotages`, in their order, each of a kind of building and its effect there,
    /// as `isValidToExecute` and `executeCrateBehavior` test and do; a fake building's damage is
    /// the most life of a fake building of `rules`, unresistable, and none for no fake; a cause
    /// for a time or cash the game does not hold.
    fn sabotage_cases(
        rules: &ZeroHourRules,
        sabotages: &[IniSabotage],
    ) -> Result<Vec<EffectCase>, PowerDropCause> {
        let names = &rules.names;
        let ms = |ms| game_time::of_ms(ms).map_err(|_| PowerDropCause::Sabotage);
        let tag = |name: &DeclaredName, negated| FilterTag {
            name: name.clone(),
            negated,
        };
        let mut cases = Vec::new();
        for sabotage in sabotages {
            let hack = || -> Result<AbilityEffect, PowerDropCause> {
                Ok(AbilityEffect::Hack {
                    modifier: names.hacked.clone(),
                    duration_ms: ms(sabotage.duration_ms)?,
                })
            };
            let steal = || -> Result<AbilityEffect, PowerDropCause> {
                let amount = u32::try_from(sabotage.cash);
                Ok(AbilityEffect::Steal {
                    resource: names.money.clone(),
                    amount: amount.map_err(|_| PowerDropCause::Sabotage)?,
                })
            };
            let (buildings, effect): (&[&DeclaredName], _) = match sabotage.kind {
                SabotageKind::PowerPlant => {
                    let duration_ms = ms(sabotage.duration_ms)?;
                    (&[&names.power_plant], AbilityEffect::Outage { duration_ms })
                }
                SabotageKind::MilitaryFactory => (
                    &[&names.barracks, &names.war_factory, &names.airfield],
                    hack()?,
                ),
                SabotageKind::CommandCenter => (&[&names.command_center], AbilityEffect::Recharge),
                SabotageKind::Superweapon => (
                    &[&names.superweapon, &names.strategy_center],
                    AbilityEffect::Recharge,
                ),
                SabotageKind::SupplyCenter => (&[&names.supply_center], steal()?),
                SabotageKind::SupplyDropzone => (&[&names.supply_dropzone], steal()?),
                SabotageKind::InternetCenter => (&[&names.internet_center], hack()?),
                SabotageKind::FakeBuilding => {
                    let Some(amount) = Self::fake_life(rules) else {
                        continue;
                    };
                    let kind = DamageType::Unresistable.kind();
                    (
                        &[&names.fake_building],
                        AbilityEffect::Damage { kind, amount },
                    )
                }
            };
            for &building in buildings {
                let mut when = vec![tag(building, false)];
                if sabotage.kind == SabotageKind::MilitaryFactory {
                    when.push(tag(&names.aircraft_carrier, true));
                }
                cases.push(EffectCase {
                    when: TagFilterData::new(when),
                    effect: effect.clone(),
                });
            }
        }
        Ok(cases)
    }

    /// Converts the hijack button `named` of the set of `producer` to a cast of the producer at an
    /// enemy vehicle within touch, made once for each producer, whose resolve captures the vehicle
    /// and spends the producer (09-zero-hour.md, A hijack captures and spends its
    /// unit); its action, unless it drops the button.
    pub(super) fn hijack<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
    ) -> Option<MadePower<'r>> {
        let made = Self::convert_hijack(cx.rules, producer).and_then(|cast| {
            let id = producer.name.id("hijack");
            let id = id.map_err(|_| PowerDropCause::LongName)?;
            let when = needed.when(&mut cx.stores.additions, &producer.name, named.button);
            let when = when.map_err(|_| PowerDropCause::LongName)?;
            self.hijacks = true;
            Ok(self.made(cx.rules, id, when, named, cast))
        });
        made.map_err(|cause| cx.stores.losses.drop(Dropped::of(named.name, cause)))
            .ok()
    }

    /// The hijack of `producer` by `rules`: a capture at an enemy of its module's kinds that no
    /// capture takes, neither an aircraft, a boat nor a drone, nor hijacked already, nor a
    /// transport that holds riders, as `ConvertToHijackedVehicleCrateCollide::isValidToExecute`
    /// tests, which then holds the modifier `hijacked`, as `executeCrateBehavior` sets the status
    /// `HIJACKED` (09-zero-hour.md, A hijack marks its vehicle); why it drops its button
    /// else.
    fn convert_hijack(
        rules: &ZeroHourRules,
        producer: &NamedObject<'_>,
    ) -> Result<AbilityCast, PowerDropCause> {
        let names = &rules.names;
        let hijack = producer.object.convert(ConvertKind::Hijack);
        let hijack = hijack.ok_or(PowerDropCause::Hijack)?;
        let required = names.mask_tags(hijack.required, false);
        let forbidden = names.mask_tags(hijack.forbidden, true);
        let (Some(mut tags), Some(forbidden)) = (required, forbidden) else {
            return Err(PowerDropCause::Hijack);
        };
        tags.extend(forbidden);
        let not = |name: &DeclaredName| FilterTag {
            name: name.clone(),
            negated: true,
        };
        let passed = [
            &names.immune_to_capture,
            &names.aircraft,
            &names.boat,
            &names.drone,
            &names.hijacked,
        ];
        tags.extend(passed.map(not));
        // A transport that holds riders is passed over: a target either of no transport or of no
        // riders.
        let either = [&names.transport, &names.holding].map(|name| FilterData {
            relations: RelationSet::Hostiles,
            tags: tags.iter().cloned().chain([not(name)]).collect(),
        });
        Ok(AbilityCast {
            targeting: Targeting::Unit(either.into()),
            range: ActionRange::meters(DOCK_RANGE),
            windup_ms: 0,
            reload_ms: 0,
            persists: None,
            effect: AbilityEffect::Capture {
                team: None,
                modifier: Some(names.hijacked.clone()),
            },
            withdraw: None,
            spending: Spending::Spent,
            kind: AbilityKind::Cast,
        })
    }

    /// Converts the car bomb button `named` of the set of `producer` to a cast of the producer at
    /// an allied or a neutral vehicle within touch, made once for each producer, whose resolve
    /// makes the vehicle a car bomb of the producer's side and spends the producer
    /// (09-zero-hour.md, A car bomb is a cast); its action, unless it drops the button.
    pub(super) fn car_bomb<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
    ) -> Option<MadePower<'r>> {
        let made = Self::convert_car_bomb(cx.rules, producer).and_then(|cast| {
            let id = producer.name.id("car_bomb");
            let id = id.map_err(|_| PowerDropCause::LongName)?;
            let when = needed.when(&mut cx.stores.additions, &producer.name, named.button);
            let when = when.map_err(|_| PowerDropCause::LongName)?;
            self.car_bombs = true;
            Ok(self.made(cx.rules, id, when, named, cast))
        });
        made.map_err(|cause| cx.stores.losses.drop(Dropped::of(named.name, cause)))
            .ok()
    }

    /// The car bomb of `producer` by `rules`: a capture for the producer's side at an allied or a
    /// neutral vehicle of its module's kinds, of a set of `CARBOMB`, no car bomb yet, neither an
    /// aircraft nor a boat, which then holds the car bomb's modifier, as
    /// `ConvertToCarBombCrateCollide::isValidToExecute` tests and `executeCrateBehavior` sets its
    /// set and defects it; why it drops its button else.
    fn convert_car_bomb(
        rules: &ZeroHourRules,
        producer: &NamedObject<'_>,
    ) -> Result<AbilityCast, PowerDropCause> {
        let names = &rules.names;
        let convert = producer.object.convert(ConvertKind::CarBomb);
        let convert = convert.ok_or(PowerDropCause::CarBomb)?;
        let required = names.mask_tags(convert.required, false);
        let forbidden = names.mask_tags(convert.forbidden, true);
        let (Some(mut tags), Some(forbidden)) = (required, forbidden) else {
            return Err(PowerDropCause::CarBomb);
        };
        tags.extend(forbidden);
        let tag = |name: &DeclaredName, negated| FilterTag {
            name: name.clone(),
            negated,
        };
        let car_bomb = names.set_condition(SetKind::Weapon, SetCondition::CarBomb);
        tags.extend([
            tag(&names.car_bombable, false),
            tag(car_bomb, true),
            tag(&names.aircraft, true),
            tag(&names.boat, true),
        ]);
        let targets = [RelationSet::Allies, RelationSet::Neutrals].map(|relations| FilterData {
            relations,
            tags: tags.clone(),
        });
        Ok(AbilityCast {
            targeting: Targeting::Unit(targets.into()),
            range: ActionRange::meters(DOCK_RANGE),
            windup_ms: 0,
            reload_ms: 0,
            persists: None,
            effect: AbilityEffect::Capture {
                team: None,
                modifier: Some(names.car_bomb.clone()),
            },
            withdraw: None,
            spending: Spending::Spent,
            kind: AbilityKind::Cast,
        })
    }

    /// Converts the button `named` of the set of `producer`, which fires its weapon of the button's
    /// slot, to a cast of the producer, made once for each producer: at a point, of the slot its
    /// lock holds (09-zero-hour.md, A fire at a point is an attack its button orders); at a unit,
    /// when the weapon kills a vehicle's pilot (09-zero-hour.md, A pilot's death leaves its
    /// vehicle to any infantry); its action, unless it drops the button. Under `NEED_UPGRADE`,
    /// the cast needs the tag of `needed` its producer holds while it or its player holds the
    /// upgrade (09-zero-hour.md, A button needs its upgrade by a tag).
    pub(super) fn fire_weapon<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
    ) -> Option<MadePower<'r>> {
        let button = named.button;
        let made = if button.options.point && button.options.clears_mines {
            Self::convert_clearing(cx.rules, producer, button.slot).and_then(|cast| {
                let id = producer.name.id("clear_mines");
                let id = id.map_err(|_| PowerDropCause::LongName)?;
                let when = needed.when(&mut cx.stores.additions, &producer.name, button);
                let when = when.map_err(|_| PowerDropCause::LongName)?;
                Ok(self.made(cx.rules, id, when, named, cast))
            })
        } else if button.options.point {
            Self::convert_point_fire(cx.rules, producer, button).and_then(|(slot, cast)| {
                let id = producer.name.id(Self::fire_kind(slot));
                let id = id.map_err(|_| PowerDropCause::LongName)?;
                let when = needed.when(&mut cx.stores.additions, &producer.name, button);
                let when = when.map_err(|_| PowerDropCause::LongName)?;
                self.locks.insert(slot);
                Ok(self.made(cx.rules, id, when, named, cast))
            })
        } else {
            Self::convert_pilot(cx.rules, producer, button.slot).and_then(|cast| {
                let id = producer.name.id("snipe");
                let id = id.map_err(|_| PowerDropCause::LongName)?;
                let when = needed.when(&mut cx.stores.additions, &producer.name, button);
                let when = when.map_err(|_| PowerDropCause::LongName)?;
                self.unmans = true;
                Ok(self.made(cx.rules, id, when, named, cast))
            })
        };
        made.map_err(|cause| cx.stores.losses.drop(Dropped::of(named.name, cause)))
            .ok()
    }

    /// The kind of the id of a fire at a point of `slot`, which a producer's id ends with.
    const fn fire_kind(slot: WeaponSlot) -> &'static str {
        match slot {
            WeaponSlot::Primary => "fire_primary",
            WeaponSlot::Secondary => "fire_secondary",
            WeaponSlot::Tertiary => "fire_tertiary",
        }
    }

    /// The slot and the cast of `button` of `producer` by `rules`, which fires the producer's
    /// weapon of its slot at a point: anywhere, at once, its `attack` the point under the slot's
    /// lock until an order comes, which the producer chases into its weapon's range, as
    /// `AIUpdateInterface::aiAttackPosition` attacks it (09-zero-hour.md, A fire at a point is an
    /// attack its button orders); why it drops the button else: a slot no lock of the producer's
    /// holds, of a weapon that drops, or a count of shots.
    fn convert_point_fire(
        rules: &ZeroHourRules,
        producer: &NamedObject<'_>,
        button: &CommandButton,
    ) -> Result<(WeaponSlot, AbilityCast), PowerDropCause> {
        let slot = button.slot.ok_or(PowerDropCause::FireWeapon)?;
        let held = CombatImport::fired_lock(producer.object, rules) == Some(slot);
        if !held || button.shots.is_some() {
            return Err(PowerDropCause::FireWeapon);
        }
        let cast = AbilityCast {
            targeting: Targeting::Point,
            range: ActionRange::Global,
            windup_ms: 0,
            reload_ms: 0,
            persists: None,
            effect: AbilityEffect::Attack {
                modifier: rules.names.weapon_lock(slot).clone(),
            },
            withdraw: None,
            spending: Spending::Kept,
            kind: AbilityKind::Cast,
        };
        Ok((slot, cast))
    }

    /// The cast of `producer`'s clearing of mines about a point by `rules`, of the weapon of `slot`
    /// its set of `MINE_CLEARING_DETAIL` names: anywhere, at once, a sweep of the point within the
    /// weapon's `ContinueAttackRange`, scanning each frame, as `privateAttackPosition` attacks
    /// the mine nearest the point and `AIAttackState` the next as each dies (09-zero-hour.md, A
    /// clearing of mines is a sweep); why it drops its button else: a slot no clearing set fills,
    /// or a weapon of no continue range, which clears nothing past its one shot at the point.
    fn convert_clearing(
        rules: &ZeroHourRules,
        producer: &NamedObject<'_>,
        slot: Option<WeaponSlot>,
    ) -> Result<AbilityCast, PowerDropCause> {
        let slot = slot.ok_or(PowerDropCause::FireWeapon)?.index();
        let sets = producer.object.fight().weapon_sets.iter();
        let mut clearing =
            sets.filter(|set| set.conditions.holds(SetCondition::MineClearingDetail));
        let weapon = clearing.find_map(|set| set.weapons[slot].as_deref());
        let weapon = weapon.and_then(|weapon| rules.weapons.get(weapon));
        let weapon = weapon.ok_or(PowerDropCause::FireWeapon)?;
        if weapon.continue_range <= 0.0 {
            return Err(PowerDropCause::FireWeapon);
        }
        let reach = game_float::to_num(weapon.continue_range);
        let reach = reach.map_err(|_| PowerDropCause::AbilityNumber)?;
        Ok(AbilityCast {
            targeting: Targeting::Point,
            range: ActionRange::Global,
            windup_ms: 0,
            reload_ms: 0,
            persists: None,
            effect: AbilityEffect::Sweep {
                reach,
                scan_ms: game_time::frames_ms(1),
            },
            withdraw: None,
            spending: Spending::Kept,
            kind: AbilityKind::Cast,
        })
    }

    /// The cast of `producer`'s weapon of `slot` by `rules`, which every weapon set of it that
    /// fills the slot names, no source chooses, and deals `KILL_PILOT` in a clip of one shot: at an
    /// enemy vehicle that is neither a drone, airborne nor unmanned, as
    /// `ActionManager::canSnipeVehicle` tests, within the weapon's range, after its pre-attack and
    /// ready again its reload after; why it drops its button else.
    fn convert_pilot(
        rules: &ZeroHourRules,
        producer: &NamedObject<'_>,
        slot: Option<WeaponSlot>,
    ) -> Result<AbilityCast, PowerDropCause> {
        let names = &rules.names;
        let slot = slot.ok_or(PowerDropCause::FireWeapon)?.index();
        let sets = producer.object.fight().weapon_sets.iter();
        let mut held = sets.filter_map(|set| {
            let weapon = set.weapons[slot].as_deref()?;
            Some((weapon, set.locked[slot]))
        });
        let first = held.next().ok_or(PowerDropCause::FireWeapon)?;
        let (weapon, locked) = first;
        if !locked || held.any(|other| other != first) {
            return Err(PowerDropCause::FireWeapon);
        }
        let weapon = rules
            .weapons
            .get(weapon)
            .ok_or(PowerDropCause::FireWeapon)?;
        let snipes = weapon.damage_type == DamageType::KillPilot
            && weapon.clip_size == 1
            && weapon.min_range <= 0.0;
        if !snipes {
            return Err(PowerDropCause::FireWeapon);
        }
        let number = |ms| game_time::of_ms(ms).map_err(|_| PowerDropCause::AbilityNumber);
        let range = game_float::to_num(weapon.range).map_err(|_| PowerDropCause::AbilityNumber)?;
        let reload_ms = u32::try_from(number(weapon.clip_reload_ms)?);
        let not = |name: &DeclaredName| FilterTag {
            name: name.clone(),
            negated: true,
        };
        let vehicle = FilterTag {
            name: names.vehicle.clone(),
            negated: false,
        };
        let passed = [&names.drone, &names.air_target, &names.unmanned].map(not);
        Ok(AbilityCast {
            targeting: Targeting::Unit(vec![FilterData {
                relations: RelationSet::Hostiles,
                tags: [vehicle].into_iter().chain(passed).collect(),
            }]),
            range: ActionRange::meters(range),
            windup_ms: number(weapon.pre_attack_ms)?,
            reload_ms: reload_ms.map_err(|_| PowerDropCause::AbilityNumber)?,
            persists: None,
            effect: AbilityEffect::Capture {
                team: Some(ImportTeam::Neutral.name()),
                modifier: Some(names.unmanned.clone()),
            },
            withdraw: None,
            spending: Spending::Kept,
            kind: AbilityKind::Shot,
        })
    }

    /// Notes that vehicles may be left unmanned when an object of `rules` sets off a neutron
    /// blast as it dies, as one blast unmans each vehicle it reaches as the shot at a pilot does
    /// (09-zero-hour.md, The neutron blast is a detonation of cases).
    pub(super) fn unman_by_blasts(&mut self, rules: &ZeroHourRules) {
        let mut blasts = rules.objects.objects();
        self.unmans |= blasts.any(|object| object.neutron_blast().is_some());
    }

    /// The crew of an unmanned vehicle, when a cast it made unmans one: the `use` of each of
    /// `vehicles`, which any infantry runs while the vehicle is unmanned, given in `additions`,
    /// and its action, a use within touch that captures the vehicle for its user, ends its
    /// modifier and spends the user, as `PhysicsBehavior::onCollide` gives a
    /// `DISABLED_UNMANNED` vehicle to the infantry that touches it (09-zero-hour.md,
    /// A pilot's death leaves its vehicle to any infantry).
    pub(super) fn crew<'v>(
        &self,
        names: &RulesNames,
        vehicles: impl IntoIterator<Item = &'v TypeName>,
        additions: &mut Additions,
    ) -> Option<(DeclaredName, ImportedAction)> {
        if !self.unmans {
            return None;
        }
        let action = DeclaredName::new("crew").expect("a declared name");
        let tag = |name: &DeclaredName| FilterTag {
            name: name.clone(),
            negated: false,
        };
        let unmanned = TagFilterData::new([tag(&names.unmanned)]);
        let used = UseData {
            action: action.clone(),
            users: FilterData {
                relations: RelationSet::All,
                tags: vec![tag(&names.infantry)],
            },
            open: Some(unmanned.clone()),
        };
        for vehicle in vehicles {
            additions.type_mut(vehicle).uses.0.push(used.clone());
        }
        let cast = AbilityCast {
            targeting: Targeting::Unit(vec![unmanned.filter().clone()]),
            range: ActionRange::meters(DOCK_RANGE),
            windup_ms: 0,
            reload_ms: 0,
            persists: None,
            effect: AbilityEffect::Crew {
                tag: names.unmanned.clone(),
            },
            withdraw: None,
            spending: Spending::Spent,
            kind: AbilityKind::Use,
        };
        let keys = cast.keys(None, None);
        let crew = ImportedAction {
            keys,
            made: MadeSection::Ability(cast),
        };
        Some((action, crew))
    }

    /// The most life of an object of `KindOf = FS_FAKE` of `rules`, rounded up, which a fake's
    /// sabotage deals it whole; none for no fake.
    fn fake_life(rules: &ZeroHourRules) -> Option<u32> {
        let fakes = rules.objects.objects();
        let fakes = fakes.filter(|object| object.kinds().holds(ObjectKind::FsFake));
        let lives = fakes.filter_map(|object| object.fight().body.map(|body| body.max));
        let most = lives.fold(None, |most: Option<f32>, life| {
            Some(most.map_or(life, |most| most.max(life)))
        })?;
        let most = game_float::to_num(most).ok()?.ceil();
        u32::try_from(most).ok()
    }

    /// The modifiers its abilities give, taken once, by `names`: of a hack, the modifier that
    /// disables its target, of the tag `disabled`, of a shot at a pilot or a neutron blast, the one
    /// that leaves its vehicle unmanned, of the tags `disabled` and `unmanned`, of a car bomb, the one of its
    /// set's tag, of a hijack, the one of the tag `hijacked`, and of a laser lock, the one of its
    /// slot's lock.
    pub(super) fn take_modifiers(
        &mut self,
        names: &RulesNames,
    ) -> impl Iterator<Item = (ModifierSource, DeclaredName, ImportedModifier)> {
        let hacks = mem::take(&mut self.hacks);
        let hacked = ImportedModifier::tagged(&names.disabled);
        let hacked = hacks.then(|| (ModifierSource::Hack, names.hacked.clone(), hacked));
        let unmans = mem::take(&mut self.unmans);
        let unmanned = ImportedModifier {
            tags: vec![names.disabled.clone(), names.unmanned.clone()],
            ..ImportedModifier::tagged(&names.disabled)
        };
        let unmanned = unmans.then(|| (ModifierSource::Pilot, names.unmanned.clone(), unmanned));
        let car_bomb = names.set_condition(SetKind::Weapon, SetCondition::CarBomb);
        let car_bomb = ImportedModifier::tagged(car_bomb);
        let car_bombs = mem::take(&mut self.car_bombs);
        let car_bomb =
            car_bombs.then(|| (ModifierSource::CarBomb, names.car_bomb.clone(), car_bomb));
        let hijacks = mem::take(&mut self.hijacks);
        let hijacked = ImportedModifier::tagged(&names.hijacked);
        let hijacked = hijacks.then(|| (ModifierSource::Hijack, names.hijacked.clone(), hijacked));
        let locks = mem::take(&mut self.locks).into_iter().map(|slot| {
            let tag = names.weapon_lock(slot).clone();
            let modifier = ImportedModifier::tagged(&tag);
            (ModifierSource::WeaponLock, tag, modifier)
        });
        hacked
            .into_iter()
            .chain(unmanned)
            .chain(car_bomb)
            .chain(hijacked)
            .chain(locks)
    }
}

/// The kind of a power that places its special object on its target, by its `Enum`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChargeKind {
    /// `SPECIAL_REMOTE_CHARGES`, which of no target detonates the charges.
    Remote,
    /// `SPECIAL_TIMED_CHARGES`.
    Timed,
    /// `SPECIAL_TANKHUNTER_TNT_ATTACK`.
    Tnt,
    /// `SPECIAL_BOOBY_TRAP`.
    BoobyTrap,
}

impl ChargeKind {
    /// The tags of each kind of unit it targets, as `canDoSpecialPowerAtObject` tests them: a
    /// building, or a vehicle, of no aircraft for the TNT; a building alone for a booby trap.
    fn targets(self, names: &RulesNames) -> Vec<Vec<FilterTag>> {
        let tag = |name: &DeclaredName, negated| FilterTag {
            name: name.clone(),
            negated,
        };
        let structure = vec![tag(&names.structure, false)];
        match self {
            Self::Remote | Self::Timed => vec![structure, vec![tag(&names.vehicle, false)]],
            Self::Tnt => {
                let vehicle = vec![tag(&names.vehicle, false), tag(&names.aircraft, true)];
                vec![structure, vehicle]
            }
            Self::BoobyTrap => vec![structure],
        }
    }

    /// How its object sticks to its target: a trap's, a booby trap's, which goes off as its
    /// building dies or is used, else a rider's (04-capabilities/actions.md, A booby trap goes off
    /// as its building is used).
    const fn stick(self) -> Stick {
        match self {
            Self::Remote | Self::Timed | Self::Tnt => Stick::Rider,
            Self::BoobyTrap => Stick::Trap,
        }
    }

    /// The id its plant's action is named by, after its unit's name.
    const fn id(self) -> &'static str {
        match self {
            Self::Remote => "remote_charge",
            Self::Timed => "timed_charge",
            Self::Tnt => "tnt",
            Self::BoobyTrap => "booby_trap",
        }
    }
}
