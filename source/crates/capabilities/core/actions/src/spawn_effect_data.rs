use std::num::NonZeroUsize;
use std::sync::Arc;

use campfire_common::{DeclaredName, Ticks};
use campfire_declarations::{BookError, Listed};
use campfire_math::Num;
use campfire_script::{ApiBuilder, CallError, Frame, ScriptCall, View};
use campfire_script::{ApiVersion, Status};
use campfire_sim::{Capability, MatchRate};
use campfire_units::{CollisionData, SpawnAt, Stick, Stuck};
use campfire_values::{Allegiance, Named, Number, Team, TypeScope, UnitType};
use serde::Deserialize;

use crate::action_target::ActionTarget;
use crate::actions_effect::{ActionsEffect, SpawnEnd};
use crate::amount::Amount;
use crate::listed_effect::EffectResolveCx;
use crate::listed_effect::EffectRuleCx;
use crate::listed_effect::effect_data::EffectData;
use crate::listed_effect::error::{EffectError, EffectRule};
use crate::listed_effect::listed_spec::EffectTo;
use crate::listed_effect::listed_spec::{ListedAt, ListedSpec};
use crate::listed_effect::{ListedEffect, ListedEffects};

/// `spawn = { unit_type, team, duration_ms, duration_ms_max, dies, stick, tethered }`: a unit of
/// the type `unit_type` of the action's package, of no box body, where the effect applies, or at
/// the point the list reached, on the mode's team `team` with no player when that is given, and
/// despawning `duration_ms` after it spawns when that is given, or a draw from it to
/// `duration_ms_max`, or dying then under `dies` (04-capabilities/actions.md, A spawn may name its
/// team; 04-capabilities/actions.md, A spawn's life may be drawn; demolitions-and-mines.md, A timed
/// charge is a spawn's life). Under `stick` it stands on the unit the effect applies to, a rider
/// that leaves as that unit dies or a trap that dies with it and goes off as a unit not friendly
/// to it acts on it (demolitions-and-mines.md, A charge is a unit stuck to its target;
/// demolitions-and-mines.md, A booby trap goes off as its building is used); under
/// `tethered` it leaves as the acting unit dies, and its `kill_tethered` kills it
/// (demolitions-and-mines.md, A remote charge waits for its maker).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnEffectData {
    pub unit_type: DeclaredName,
    pub team: Option<DeclaredName>,
    pub duration_ms: Option<Number>,
    pub duration_ms_max: Option<Number>,
    #[serde(default)]
    pub dies: bool,
    #[serde(default)]
    pub stick: Option<Stick>,
    #[serde(default)]
    pub tethered: bool,
}

/// A listed spawn, its type and team resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SpawnEffectSpec {
    unit_type: UnitType,
    team: Option<Team>,
    life: Option<SpawnLife>,
    stick: Option<Stick>,
    tethered: bool,
}

/// A spawn's life: its least, the most a draw reaches, and whether its end is a death.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SpawnLife {
    least: Amount,
    most: Option<Amount>,
    dies: bool,
}

impl SpawnLife {
    /// The end of a spawn's life in `frame` at `rate`: after its ticks, a death or a leave.
    fn end(self, frame: &mut Frame, rate: MatchRate) -> SpawnEnd {
        let ticks = self.ticks(frame, rate);
        if self.dies {
            SpawnEnd::Dies(ticks)
        } else {
            SpawnEnd::Leaves(ticks)
        }
    }

    /// Its ticks in `frame` at `rate`: its least, or a draw of whole ticks from it to its most,
    /// of the acting unit's sequence; a most below the least draws the least.
    fn ticks(self, frame: &mut Frame, rate: MatchRate) -> Ticks {
        let least = self.least.duration(frame, rate);
        let Some(most) = self.most else {
            return least;
        };
        let most = most.duration(frame, rate).max(least);
        let span = usize::try_from(most.get() - least.get() + 1)
            .ok()
            .and_then(NonZeroUsize::new)
            .expect("a u32 of milliseconds spans a usize of ticks, at least one");
        let drawn = frame
            .extension_mut::<ScriptCall>()
            .expect("every match with lists draws")
            .pick(span);
        Ticks::new(least.get() + u64::try_from(drawn).expect("a usize fits a u64"))
    }
}

impl Listed for SpawnEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "spawn";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn into_listed(self) -> Arc<dyn ListedEffect> {
        Arc::new(self)
    }

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for SpawnEffectData {
    fn needs(&self) -> Option<Capability> {
        None
    }

    fn numbers(&self) -> Vec<&Number> {
        self.durations()
    }

    fn durations(&self) -> Vec<&Number> {
        self.duration_ms
            .iter()
            .chain(&self.duration_ms_max)
            .collect()
    }

    fn counts(&self) -> Vec<&Number> {
        Vec::new()
    }

    fn modifier(&self) -> Option<&DeclaredName> {
        None
    }

    fn held(&self) -> Vec<&EffectData> {
        Vec::new()
    }

    // A stuck spawn stands on a unit.
    fn takes_point(&self) -> bool {
        self.stick.is_none()
    }

    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError> {
        let spawned = cx.package_type(&self.unit_type);
        let Some(spawned) = spawned.filter(|unit| !unit.delivers()) else {
            return Err(cx.unknown(UnitType::NAMES, &self.unit_type));
        };
        let collision = spawned.section::<CollisionData>();
        if collision.is_some_and(|collision| collision.shape.is_box()) {
            return Err(cx.fail(EffectRule::SpawnBox));
        }
        if self.duration_ms.is_none() && self.duration_ms_max.is_some() {
            return Err(cx.fail(EffectRule::SpawnMaxAlone));
        }
        if self.duration_ms.is_none() && self.dies {
            return Err(cx.fail(EffectRule::SpawnDiesAlone));
        }
        Ok(())
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Arc<dyn ListedSpec>, EffectError> {
        Ok(Arc::new(SpawnEffectSpec {
            unit_type: cx.names().named::<UnitType>((
                TypeScope::of_package(cx.names().package()),
                self.unit_type.as_str(),
            ))?,
            team: self
                .team
                .as_ref()
                .map(|team| cx.names().named::<Team>(team.as_str()))
                .transpose()?,
            life: match &self.duration_ms {
                Some(least) => Some(SpawnLife {
                    least: cx.amount(least)?,
                    most: cx.amount_if(self.duration_ms_max.as_ref())?,
                    dies: self.dies,
                }),
                None => None,
            },
            stick: self.stick,
            tethered: self.tethered,
        }))
    }
}

impl ListedSpec for SpawnEffectSpec {
    /// Queues the unit where the acting unit stands, for a spawn to the source, or at the point
    /// or the unit the list reached, on its team with no player, or of the caster's allegiance as
    /// its action began, which a delivery's list keeps once its caster is gone, stuck to the unit
    /// it applies to and tethered to the acting unit when it is so. A spawn to the source of a
    /// caster gone spawns nothing, as it has no place, as the area of a land does, and nor does a
    /// tethered spawn of a caster gone, which would leave at once.
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let tethered = match (self.tethered, frame.acting()) {
            (false, _) => None,
            (true, Some(maker)) => Some(maker),
            (true, None) => return Ok(()),
        };
        let allegiance = frame
            .allegiance()
            .expect("an action's list runs for its caster's allegiance");
        let position = match (at.to, at.reached) {
            (EffectTo::Source, _) => {
                let Some(source) = frame.acting().and_then(|id| view.row(id)) else {
                    return Ok(());
                };
                source.position
            }
            (EffectTo::Reached, ActionTarget::Point(point)) => point,
            (EffectTo::Reached, ActionTarget::Unit(id)) => {
                view.row(id)
                    .expect("a list reaches a unit the view holds")
                    .position
            }
            (EffectTo::Reached, ActionTarget::None) => {
                unreachable!("the load lets a spawn reach no place only from the source")
            }
        };
        let spawn = SpawnAt {
            id: frame.take_id(),
            unit_type: self.unit_type,
            side: self
                .team
                .map_or(allegiance, |team| Allegiance { team, owner: None }),
            position,
            angle: Num::ZERO,
            variation: None,
        };
        let stuck = self.stick.map(|stick| Stuck::to(at.unit(frame), stick));
        let life = self.life.map(|life| life.end(frame, view.rate()));
        frame.queue(ActionsEffect::Spawn {
            at: spawn,
            life,
            stuck,
            tethered,
        });
        Ok(())
    }
}
