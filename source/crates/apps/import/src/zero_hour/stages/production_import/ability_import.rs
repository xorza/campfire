use std::collections::BTreeSet;
use std::mem;

use campfire_actions::ActionRange;
use campfire_common::DeclaredName;
use campfire_math::Distance;
use campfire_values::{FilterData, FilterTag, RelationSet, TagFilterData};

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::object_ini::ini_sabotage::{IniSabotage, SabotageKind};
use crate::zero_hour::format::ini::object_ini::ini_special_ability::IniSpecialAbility;
use crate::zero_hour::format::ini::object_ini::object_kinds::ObjectKind;
use crate::zero_hour::format::ini::special_power_ini::SpecialPowerKind;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::stages::production_import::ability_cast::{
    AbilityCast, AbilityEffect, EffectCase, Persistence, Spending,
};
use crate::zero_hour::stages::production_import::needed_upgrades::NeededUpgrades;
use crate::zero_hour::stages::production_import::power_import::MadePower;
use crate::zero_hour::stages::production_import::{
    ImportedAction, MadeSection, NamedButton, ProductionImport, action_message,
};
use crate::zero_hour::stages::supply_import::DOCK_RANGE;
use crate::zero_hour::types::import_names::NamedObject;

/// The special abilities production converts to casts of their units, each action made once, and
/// whether one of them hacks, whose modifier it gives the mode as the walk ends.
#[derive(Debug, Default)]
pub(crate) struct AbilityImport {
    /// The casts made, by their ids.
    made: BTreeSet<DeclaredName>,
    hacks: bool,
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
    /// (capture-hack-and-sabotage.md, A special ability is a cast): of the effect of its power's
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
                ("capture", names.captured.to_vec(), AbilityEffect::Capture)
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
            SpecialPowerKind::Other => return Err(PowerDropCause::Ability),
        };
        let cast = Self::cast(module, power.reload_ms, effect, targets)?;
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
            keys: cast.keys(when, &message),
            made: MadeSection::Ability(cast),
        });
        MadePower {
            id,
            message,
            text,
            action,
            sciences: Vec::new(),
            unit: None,
        }
    }

    /// The cast of `module`, its power ready again after `reload_ms`, that does `effect` at a unit
    /// of `targets`: its range its `StartAbilityRange`, everywhere for the original's of no
    /// bound, its windup its unpack and its preparation, and of a `PersistentPrepTime`, its
    /// persistence, each in the game's frames; a cause for a range below 0 or a time below 0 or
    /// past what the game counts.
    fn cast(
        module: &IniSpecialAbility,
        reload_ms: u32,
        effect: AbilityEffect,
        targets: Vec<FilterData>,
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
        Ok(AbilityCast {
            targets,
            range,
            windup_ms: ms(module.unpack_ms)? + ms(module.prep_ms)?,
            reload_ms,
            persists,
            effect,
            spending: Spending::Kept,
        })
    }

    /// Converts the sabotage button `named` of the set of `producer` to a cast of the producer at
    /// an enemy building within touch, made once for each producer: the first case of its
    /// `Sabotage*CrateCollide`s, in its order, whose kind of building the target is, then the
    /// producer leaves (capture-hack-and-sabotage.md, A sabotage is a cast that spends its unit);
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
            targets: targets.collect(),
            range: ActionRange::meters(DOCK_RANGE),
            windup_ms: 0,
            reload_ms: 0,
            persists: None,
            effect: AbilityEffect::First(cases),
            spending: Spending::Spent,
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
    /// and spends the producer (capture-hack-and-sabotage.md, A hijack captures and spends its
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
            Ok(self.made(cx.rules, id, when, named, cast))
        });
        made.map_err(|cause| cx.stores.losses.drop(Dropped::of(named.name, cause)))
            .ok()
    }

    /// The hijack of `producer` by `rules`: a capture at an enemy of its module's kinds that no
    /// capture takes, neither an aircraft, a boat nor a drone, nor a transport that holds riders,
    /// as `ConvertToHijackedVehicleCrateCollide::isValidToExecute` tests; why it drops its button
    /// else.
    fn convert_hijack(
        rules: &ZeroHourRules,
        producer: &NamedObject<'_>,
    ) -> Result<AbilityCast, PowerDropCause> {
        let names = &rules.names;
        let hijack = producer.object.hijack().ok_or(PowerDropCause::Hijack)?;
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
        ];
        tags.extend(passed.map(not));
        // A transport that holds riders is passed over: a target either of no transport or of no
        // riders.
        let either = [&names.transport, &names.holding].map(|name| FilterData {
            relations: RelationSet::Hostiles,
            tags: tags.iter().cloned().chain([not(name)]).collect(),
        });
        Ok(AbilityCast {
            targets: either.into(),
            range: ActionRange::meters(DOCK_RANGE),
            windup_ms: 0,
            reload_ms: 0,
            persists: None,
            effect: AbilityEffect::Capture,
            spending: Spending::Spent,
        })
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

    /// The modifiers its abilities give, taken once: of a hack, the modifier that disables its
    /// target, of the tag `disabled`, by `names`.
    pub(super) fn take_modifiers(
        &mut self,
        names: &RulesNames,
    ) -> impl Iterator<Item = (ModifierSource, DeclaredName, ImportedModifier)> {
        let hacks = mem::take(&mut self.hacks);
        let hacked = ImportedModifier::tagged(&names.disabled);
        hacks
            .then(|| (ModifierSource::Hack, names.hacked.clone(), hacked))
            .into_iter()
    }
}
