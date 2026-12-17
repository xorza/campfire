use std::collections::BTreeMap;
use std::num::NonZeroU8;

use campfire_client_files::{
    DamageLook, DamageStage, NodeSpread, StageEffect, StagePlace, StagePlay, StageWhen, TagWhen,
};
use campfire_common::DeclaredName;
use campfire_math::Num;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::game_data_ini::BodySystem;
use crate::zero_hour::format::ini::object_ini::fight_data::BodyKind;
use crate::zero_hour::format::ini::object_ini::ini_damage_fx::{
    BodyState, DamageFxAt, DamageFxKind, DamageFxPlay, DamageFxWhen,
};
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::looks::axes;
use crate::zero_hour::looks::model_nodes::ModelNodes;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::effect_drop_cause::EffectDropCause;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::rules::import_name::ImportName;

/// The import of the effects an object plays by its damage (02-engine-core.md, A look plays effects
/// by its unit's damage): the shares of its most life at or below which an object is damaged and
/// really damaged, the systems a body spreads over its bones, and the tag of an object aflame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DamageImport<'a> {
    pub(crate) shares: [Num; 2],
    pub(crate) body: &'a [BodySystem; 7],
    pub(crate) aflame: &'a DeclaredName,
}

/// What an object's models hold of the bones its damage names, each name in lowercase: of each
/// bone, its node's name, of the first model that holds it; and of each prefix, the nodes' names
/// of its numbers from 01 of the model that holds the most of them in a row, as each model's
/// run from 01 is a run of the longest's.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct DamageBones {
    named: BTreeMap<String, Option<String>>,
    runs: BTreeMap<String, Vec<String>>,
}

impl DamageBones {
    /// The bones `object`'s damage names, none of them found yet, of the body systems `body`.
    pub(crate) fn of(object: &IniObject, body: &[BodySystem; 7]) -> Self {
        let mut bones = Self::default();
        let effects = object.damage_fx().iter().flat_map(|module| &module.effects);
        for effect in effects {
            match &effect.at {
                DamageFxAt::Loc(_) => {}
                DamageFxAt::Bone(name) => {
                    bones.named.insert(name.to_ascii_lowercase(), None);
                }
                DamageFxAt::RandomBone(prefix) => {
                    bones.runs.insert(prefix.to_ascii_lowercase(), Vec::new());
                }
            }
        }
        if Self::spreads(object) {
            for system in body.iter().filter(|system| !system.prefix.is_empty()) {
                bones
                    .runs
                    .insert(system.prefix.to_ascii_lowercase(), Vec::new());
            }
        }
        bones
    }

    /// Whether `object`'s body spreads systems over its bones: an active body's, as
    /// `InactiveBody` has none.
    fn spreads(object: &IniObject) -> bool {
        let body = object.fight().body.as_ref();
        body.is_some_and(|body| body.kind != BodyKind::Other)
    }

    /// Finds the bones of a model of `nodes`.
    pub(crate) fn add(&mut self, nodes: &ModelNodes) {
        for (name, found) in &mut self.named {
            if found.is_none() {
                *found = nodes.pivot_name(name).map(str::to_owned);
            }
        }
        for (prefix, run) in &mut self.runs {
            let numbered = nodes.numbered(prefix);
            if numbered.len() > run.len() {
                *run = numbered.into_iter().map(str::to_owned).collect();
            }
        }
    }

    /// The node of the bone `name`, none for one no model holds.
    fn node(&self, name: &str) -> Option<&str> {
        self.named.get(&name.to_ascii_lowercase())?.as_deref()
    }

    /// The first `most` nodes of the bones of `prefix` and a number.
    fn run(&self, prefix: &str, most: usize) -> &[String] {
        let run = self.runs.get(&prefix.to_ascii_lowercase());
        run.map_or(&[], |run| &run[..run.len().min(most)])
    }
}

impl DamageImport<'_> {
    /// The most bones of a prefix a body spreads its systems over, `ActiveBody`'s `MAX_BONES`.
    const BODY_BONES: usize = 16;

    /// The look of `object`'s effects by its damage, its bones found in `bones`; none for an
    /// object of none. A `TransitionDamageFX` plays each effect as its state worsens to the
    /// effect's, none of `PristineFXList` and its kin, which no state worsens to; a
    /// `BoneFXUpdate` after its delay in its state, its `PSys` systems and its lists alike, as
    /// `doParticleSystemAtBone` attaches a system; each at its `Loc`, its bone, or one drawn of
    /// its numbered bones, at its object for a bone none of its models holds, as `Bone:None`
    /// plays at the origin. An active body spreads its `AutoFire` and `AutoSmoke` systems over
    /// its prefixes' bones, of an object that may burn the swapped systems, twice as many, and
    /// its `AutoAflame` systems while it burns (`ActiveBody::updateBodyParticleSystems`). It
    /// counts each creation list, each filter of damage types and each number no time holds;
    /// and a look of more nodes than one holds, which it drops.
    pub(crate) fn look(
        &self,
        object: &IniObject,
        bones: &DamageBones,
        losses: &mut LossLog,
    ) -> Result<Option<DamageLook>, ZeroHourError> {
        let name = &object.name;
        let mut stages: [Vec<StageEffect>; 4] = Default::default();
        for module in object.damage_fx() {
            if module.refused.iter().any(|refused| !refused.is_empty()) {
                losses.drop(Dropped::of(name, EffectDropCause::DamageKinds));
            }
            for effect in &module.effects {
                if module.kind == DamageFxKind::Transition && effect.state == BodyState::Pristine {
                    continue;
                }
                let play = match &effect.play {
                    DamageFxPlay::List(list) => {
                        StagePlay::List(ImportName::latin(list).declared()?)
                    }
                    DamageFxPlay::System(system) => {
                        StagePlay::System(ImportName::latin(system).declared()?)
                    }
                    DamageFxPlay::Creation(_) => {
                        losses.drop(Dropped::of(name, EffectDropCause::DamageCreation));
                        continue;
                    }
                };
                let delayed = |delay| Self::delay(delay).ok_or(EffectDropCause::Number);
                let when = match effect.when {
                    DamageFxWhen::Worsens => Ok(StageWhen::Falls),
                    DamageFxWhen::Once(delay) => {
                        delayed(delay).map(|delay_ms| StageWhen::After { delay_ms })
                    }
                    DamageFxWhen::Again(delay) => {
                        delayed(delay).map(|delay_ms| StageWhen::Every { delay_ms })
                    }
                };
                let when = match when {
                    Ok(when) => when,
                    Err(cause) => {
                        losses.drop(Dropped::of(name, cause));
                        continue;
                    }
                };
                let at = match &effect.at {
                    DamageFxAt::Loc(loc) => {
                        let offset = axes::y_up(*loc).map(game_float::to_num);
                        let [Ok(x), Ok(y), Ok(z)] = offset else {
                            losses.drop(Dropped::of(name, EffectDropCause::Number));
                            continue;
                        };
                        StagePlace::Unit([x, y, z])
                    }
                    DamageFxAt::Bone(bone) => bones
                        .node(bone)
                        .map_or(StagePlace::Unit([Num::ZERO; 3]), |node| {
                            StagePlace::Node(node.to_owned())
                        }),
                    DamageFxAt::RandomBone(prefix) => {
                        match bones.run(prefix, DamageLook::MOST_LISTED) {
                            [] => StagePlace::Unit([Num::ZERO; 3]),
                            run => StagePlace::AnyOf(run.to_vec()),
                        }
                    }
                };
                stages[effect.state.index()].push(StageEffect { play, at, when });
            }
        }
        let spreads = if DamageBones::spreads(object) {
            self.spreads(object.flammable().is_some(), bones, |cause| {
                losses.drop(Dropped::of(name, cause));
            })?
        } else {
            Vec::new()
        };
        if spreads.is_empty() && stages.iter().all(Vec::is_empty) {
            return Ok(None);
        }
        let [damaged, really_damaged] = self.shares;
        let aboves = [Some(damaged), Some(really_damaged), Some(Num::ZERO), None];
        let stages = aboves
            .into_iter()
            .zip(stages)
            .map(|(above, effects)| DamageStage { above, effects })
            .collect();
        let look = DamageLook::new(stages, spreads);
        if look.is_none() {
            losses.drop(Dropped::of(name, EffectDropCause::DamageNodes));
        }
        Ok(look)
    }

    /// A delay of `delay`, its least and its most milliseconds, each rounded to a whole one, as
    /// `parseDurationReal` keeps a real count of frames and `BoneFXUpdate` rounds the frame it
    /// draws; none for one below 0, past a `u32`, or out of order.
    fn delay(delay: [f32; 2]) -> Option<[u32; 2]> {
        let ms = |ms: f32| {
            let ms = ms.round();
            #[expect(
                clippy::cast_sign_loss,
                reason = "a whole count from 0 below 2³², the first `f32` past a `u32`, which `as` keeps exact"
            )]
            (0.0..u32::MAX as f32).contains(&ms).then_some(ms as u32)
        };
        let delay = [ms(delay[0])?, ms(delay[1])?];
        (delay[0] <= delay[1]).then_some(delay)
    }

    /// The systems a body spreads over the bones of `bones`, those of an object that `burns`
    /// swapped while it is aflame, each of a prefix and a system; `count` counts a most no byte
    /// holds.
    fn spreads(
        &self,
        burns: bool,
        bones: &DamageBones,
        mut count: impl FnMut(EffectDropCause),
    ) -> Result<Vec<NodeSpread>, ZeroHourError> {
        let [
            fire_small,
            fire_medium,
            fire_large,
            smoke_small,
            smoke_medium,
            smoke_large,
            aflame,
        ] = self.body;
        let (lacks, holds) = if burns {
            (
                Some(TagWhen::Lacks(self.aflame.clone())),
                Some(TagWhen::Holds(self.aflame.clone())),
            )
        } else {
            (None, None)
        };
        let mut spreads = Vec::new();
        let mut spread = |prefix: &BodySystem, system: &BodySystem, times: i32, tag| {
            if prefix.prefix.is_empty() || system.system.is_empty() || prefix.most <= 0 {
                return Ok(());
            }
            let run = bones.run(&prefix.prefix, Self::BODY_BONES);
            if run.is_empty() {
                return Ok(());
            }
            let most = prefix.most.checked_mul(times).map(u8::try_from);
            let Some(Ok(most)) = most else {
                count(EffectDropCause::Number);
                return Ok(());
            };
            spreads.push(NodeSpread {
                system: ImportName::latin(&system.system).declared()?,
                nodes: run.to_vec(),
                most: NonZeroU8::new(most).expect("a most above 0 times 1 or 2"),
                tag,
            });
            Ok::<(), ZeroHourError>(())
        };
        let own = [
            fire_small,
            fire_medium,
            fire_large,
            smoke_small,
            smoke_medium,
            smoke_large,
        ];
        for system in own {
            spread(system, system, 1, lacks.clone())?;
        }
        if burns {
            // Aflame, a small fire burns as a medium, a medium and a large as a large, and each
            // smoke as a small fire, twice as many.
            let swapped = [
                fire_medium,
                fire_large,
                fire_large,
                fire_small,
                fire_small,
                fire_small,
            ];
            for (prefix, system) in own.into_iter().zip(swapped) {
                spread(prefix, system, 2, holds.clone())?;
            }
            spread(aflame, aflame, 2, holds)?;
        }
        Ok(spreads)
    }
}

#[cfg(test)]
mod tests;
