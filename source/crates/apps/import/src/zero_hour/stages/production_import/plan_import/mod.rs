use std::collections::{BTreeMap, BTreeSet};

use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_stats::HeldSources;
use campfire_values::{FilterData, FilterTag, Number, RelationSet, Scalar, Stat, TagFilterData};

use crate::zero_hour::format::error::FloatError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::battle_plan::BattlePlan;
use crate::zero_hour::format::ini::game_data_ini::PlanBonus;
use crate::zero_hour::format::ini::object_ini::ini_battle_plan::IniBattlePlan;
use crate::zero_hour::loss::button_drop_cause::ButtonDropCause;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::modifiers::imported_modifier::{ImportedModifier, ImportedStat};
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::stages::production_import::plan_cast::PlanCast;
use crate::zero_hour::stages::production_import::plan_names::PlanNames;
use crate::zero_hour::stages::production_import::power_import::MadePower;
use crate::zero_hour::stages::production_import::{
    ImportedAction, MadeSection, NamedButton, ProductionImport, action_message,
};
use crate::zero_hour::types::additions::Additions;
use crate::zero_hour::types::import_names::{NamedObject, NamedType, ProjectileNames};
use crate::zero_hour::types::needed_upgrades::NeededUpgrades;

/// The battle plans production converts (09-zero-hour.md, A battle plan is a cast and a
/// chain of modifiers): the plan of the first center whose module converts, which every center
/// shares, as the mode's one table holds each plan's modifiers once, and the casts made, each
/// once.
#[derive(Debug, Default)]
pub(crate) struct PlanImport {
    plan: Option<PlanTimes>,
    made: BTreeSet<DeclaredName>,
}

/// A converted `BattlePlanUpdate`: its module, and its times in the milliseconds of the game's
/// frames.
#[derive(Debug, Clone, PartialEq)]
struct PlanTimes {
    module: IniBattlePlan,
    animation_ms: [u64; BattlePlan::ALL.len()],
    idle_ms: u64,
    paralyze_ms: u64,
}

/// A plan's modifiers and the start actions of their chain, as `PlanImport::chain` gives them.
#[derive(Debug, Default)]
pub(super) struct PlanChain {
    pub(super) modifiers: Vec<(DeclaredName, ImportedModifier)>,
    pub(super) starts: Vec<(DeclaredName, ImportedAction)>,
}

impl PlanImport {
    /// Converts the plan button `named` of the set of `producer`, of the power of its
    /// `BattlePlanUpdate`, to a cast of the plan its options choose, made once for each producer
    /// and plan: refused while its center holds that plan or one under way, and, under
    /// `NEED_UPGRADE`, of the tag of `needed` its producer holds while it or its player holds the
    /// upgrade; its action, unless it drops the button: of no plan, of a module whose time is no
    /// frame the game holds or none of a plan's animation, or of a module other than the first
    /// center's, whose modifiers the mode holds.
    pub(super) fn plan<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
    ) -> Option<MadePower<'r>> {
        let (rules, button) = (cx.rules, named.button);
        let module = producer.object.battle_plan();
        let module = module.expect("production routes a plan's button by its module");
        let mut drop = |cause| {
            cx.stores.losses.drop(Dropped::of(named.name, cause));
            None
        };
        let Some(plan) = BattlePlan::of_options(button.options.numbered) else {
            return drop(ButtonDropCause::NoPlan);
        };
        let Some(times) = PlanTimes::of(module) else {
            return drop(ButtonDropCause::BadTime);
        };
        let paralyzes = times.paralyze_ms > 0;
        match &self.plan {
            Some(first) if *first != times => return drop(ButtonDropCause::OtherPlan),
            Some(_) => {}
            None => self.plan = Some(times),
        }
        let Ok(id) = producer.name.id(&format!("plan_{}", plan.name())) else {
            return drop(ButtonDropCause::LongName);
        };
        let Ok(when) = needed.when(&mut cx.stores.additions, &producer.name, button) else {
            return drop(ButtonDropCause::LongName);
        };
        let names = &rules.names;
        let refused = [&names.plans[plan.index()], &names.plan_changing].map(|tag| FilterTag {
            name: tag.clone(),
            negated: true,
        });
        let held = when.map(|when| when.filter().tags.clone());
        let when = TagFilterData::new(held.into_iter().flatten().chain(refused));
        let message = action_message(&id);
        let text = ProductionImport::text(&rules.strings, button, named.name);
        let action = self.made.insert(id.clone()).then(|| ImportedAction {
            keys: PlanCast::keys(when, &message),
            made: MadeSection::Plan(PlanCast::of(plan, names, paralyzes)),
        });
        Some(MadePower {
            id,
            message,
            text,
            action,
            run_actions: BTreeMap::new(),
            sciences: Vec::new(),
            unit: None,
        })
    }

    /// Tags each member of the plan, units of any of its `ValidMemberKindOf` and none of its
    /// `InvalidMemberKindOf`, of `types` but the projectiles, in `additions`, by `names`' tag, as
    /// `localApplyBattlePlanBonusesToObject` tests them; none when no plan converted.
    pub(crate) fn members(
        &self,
        types: &ProjectileNames<'_>,
        names: &RulesNames,
        additions: &mut Additions,
    ) {
        let Some(PlanTimes { module, .. }) = &self.plan else {
            return;
        };
        for NamedType {
            name,
            object,
            imported,
        } in types.types()
        {
            let kinds = object.kinds();
            if !imported.is_projectile()
                && kinds.any_of(module.members.kinds)
                && !kinds.any_of(module.not_members.kinds)
            {
                additions
                    .type_mut(name)
                    .tags
                    .push(names.plan_member.clone());
            }
        }
    }

    /// The plan's modifiers and the start actions of their chain, by `names` and the plans'
    /// weapon bonuses `bonuses`; none when no plan converted, and an error for a scalar that is no
    /// number the engine holds.
    pub(super) fn chain(
        &self,
        names: &RulesNames,
        bonuses: &[PlanBonus; BattlePlan::ALL.len()],
    ) -> Result<PlanChain, FloatError> {
        match &self.plan {
            Some(times) => times.chain(names, bonuses),
            None => Ok(PlanChain::default()),
        }
    }
}

impl PlanTimes {
    /// The times of `module`; none for a time of no frame the game holds, or a plan's animation
    /// of none.
    fn of(module: &IniBattlePlan) -> Option<Self> {
        let ms = |ms: i32| game_time::of_ms(ms).ok();
        let mut animation_ms = [0; BattlePlan::ALL.len()];
        for (at, &time) in animation_ms.iter_mut().zip(&module.animation_ms) {
            *at = ms(time).filter(|&ms| ms > 0)?;
        }
        Some(Self {
            module: module.clone(),
            animation_ms,
            idle_ms: ms(module.idle_ms)?,
            paralyze_ms: ms(module.paralyze_ms)?,
        })
    }

    /// Each plan's modifiers and start actions, by `names` and `bonuses`, as `PlanImport::chain`.
    fn chain(
        &self,
        names: &RulesNames,
        bonuses: &[PlanBonus; BattlePlan::ALL.len()],
    ) -> Result<PlanChain, FloatError> {
        let module = &self.module;
        let less_one = |factor: f32| {
            let value = game_float::to_num(factor - 1.0)?;
            Ok::<_, FloatError>(
                (value != Num::ZERO).then_some(Number::Value(Scalar::Decimal(value))),
            )
        };
        let ms = |ms: u64| Number::from(i64::try_from(ms).expect("a frame's ms the game holds"));
        let members = FilterData {
            relations: RelationSet::Allies,
            tags: vec![FilterTag {
                name: names.plan_member.clone(),
                negated: false,
            }],
        };
        let mut chain = PlanChain::default();
        for plan in BattlePlan::ALL {
            let PlanNames {
                held,
                given,
                unpacking,
            } = PlanNames::of(plan);
            let bonus = bonuses[plan.index()];
            let mut given_stats: Vec<(Stat, Option<Number>)> = vec![
                (names.plan_damage.clone(), less_one(bonus.damage)?),
                (names.plan_range.clone(), less_one(bonus.range)?),
                (names.plan_rate.clone(), less_one(bonus.rate_of_fire)?),
            ];
            let mut held_mod = ImportedModifier {
                player: Some(given.clone()),
                tags: vec![names.plans[plan.index()].clone(), names.plan_active.clone()],
                ..ImportedModifier::default()
            };
            match plan {
                BattlePlan::Bombardment => {}
                BattlePlan::HoldTheLine => {
                    given_stats.push((names.damage_taken.clone(), less_one(module.armor_scalar)?));
                    if let Some(life) = less_one(module.center_life_scalar)? {
                        held_mod
                            .stats
                            .insert(names.life_stat.clone(), ImportedStat::Pct(life));
                    }
                }
                BattlePlan::SearchAndDestroy => {
                    given_stats.push((names.sight_scale.clone(), less_one(module.sight_scalar)?));
                    if let Some(sight) = less_one(module.center_sight_scalar)? {
                        held_mod
                            .stats
                            .insert(names.sight_scale.clone(), sight.into());
                    }
                    if module.center_detects {
                        held_mod.tags.push(names.detector.clone());
                    }
                }
            }
            let given_stats = given_stats
                .into_iter()
                .filter_map(|(stat, value)| Some((stat, value?)));
            // The player counts each plan once, however many centers hold it.
            let given_mod = ImportedModifier {
                affects: Some(members.clone()),
                held_sources: Some(HeldSources::One),
                ..ImportedModifier::adding(given_stats)
            };
            let unpacking_mod = ImportedModifier {
                duration_ms: Some(ms(self.animation_ms[plan.index()])),
                expire_action: Some(held.clone()),
                ..ImportedModifier::tagged(&names.plan_changing)
            };
            for from in BattlePlan::ALL.into_iter().filter(|&from| from != plan) {
                let packing = PlanNames::packing(from, plan);
                let packing_ms = self.animation_ms[from.index()] + self.idle_ms;
                let packing_mod = ImportedModifier {
                    duration_ms: Some(ms(packing_ms)),
                    expire_action: Some(unpacking.clone()),
                    ..ImportedModifier::tagged(&names.plan_changing)
                };
                chain.modifiers.push((packing, packing_mod));
            }
            for modifier in [&held, &unpacking] {
                let action = ImportedAction::applying(modifier);
                chain.starts.push((modifier.clone(), action));
            }
            chain.modifiers.extend([
                (held, held_mod),
                (given, given_mod),
                (unpacking, unpacking_mod),
            ]);
        }
        if self.paralyze_ms > 0 {
            let paralyzed = PlanNames::paralyzed();
            let paralysis_mod = ImportedModifier {
                duration_ms: Some(ms(self.paralyze_ms)),
                player: Some(paralyzed.clone()),
                ..ImportedModifier::default()
            };
            let paralyzed_mod = ImportedModifier {
                affects: Some(members),
                held_sources: Some(HeldSources::One),
                ..ImportedModifier::tagged(&names.disabled)
            };
            chain.modifiers.extend([
                (PlanNames::paralysis(), paralysis_mod),
                (paralyzed, paralyzed_mod),
            ]);
        }
        Ok(chain)
    }
}

#[cfg(test)]
mod tests;
