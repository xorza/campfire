use std::num::{NonZeroI64, NonZeroUsize};

use campfire_actions::{
    ActionKind, ActionTarget, Amount, EffectData, EffectError, EffectResolveCx, EffectRuleCx,
    EffectTo, ListedAt, ListedEffect, ListedEffects, ListedSpec,
};
use campfire_common::{DeclaredName, Ticks};
use campfire_declarations::{BookError, Listed};
use campfire_math::{Distance, Num, Rounding, SinCos, Vec3};
use campfire_navigation::FlightData;
use campfire_script::{ApiBuilder, ApiVersion, CallError, Frame, ScriptCall, Status, View};
use campfire_sim::Capability;
use campfire_values::{ActionId, Named, Number, TypeScope, UnitType};
use serde::Deserialize;

use crate::airfields_effect::{AirfieldsEffect, RunDraw};
use crate::dive_data::DiveData;
use crate::drops_data::DropsData;
use crate::error::RunError;
use crate::formation_data::FormationData;
use crate::orbit_data::{OrbitData, OrbitFireData, SecondData};
use crate::run_dive::{DivePlan, RunStrafe};
use crate::run_drops::RunDrops;
use crate::run_edge::RunEdge;
use crate::run_end::RunEnd;
use crate::run_open_data::{RunOpen, RunOpenData};
use crate::run_orbit::{FirePlan, OrbitPlan, SecondPlan};

/// `run = { unit_type, edge, lead, formation, drops, dive, orbit, delay_ms_max, open }`: aircraft
/// of the type `unit_type` of the action's package, a winged flier, fly in from the play area's
/// `edge`, the side nearest the acting unit by default, `lead` meters back, toward the point the
/// list reached or the unit it applies to, moved to `open` ground, if any, in their `formation`,
/// each after a wait of whole ticks drawn
/// from none to `delay_ms_max`, as `DelayDeliveryMax` disables each transport, deliver their
/// `drops`, `dive` at where they drop, or `orbit` the point, and fly on off the map, as Zero
/// Hour's `DeliverPayloadNugget` makes its transports
/// (04-capabilities/airfields.md, A run is an effect of airfields). It gives scripts no call, as a
/// spawn gives none.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunEffectData {
    pub unit_type: DeclaredName,
    #[serde(default)]
    pub edge: RunEdge,
    #[serde(default)]
    pub lead: Num,
    #[serde(default)]
    pub formation: FormationData,
    #[serde(default)]
    pub drops: Option<DropsData>,
    #[serde(default)]
    pub dive: Option<DiveData>,
    #[serde(default)]
    pub orbit: Option<OrbitData>,
    #[serde(default)]
    pub delay_ms_max: Option<Number>,
    #[serde(default)]
    pub open: Option<RunOpenData>,
}

/// A listed run, its names resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RunEffectSpec {
    unit_type: UnitType,
    edge: RunEdge,
    lead: Num,
    formation: FormationData,
    drops: Option<DropsSpec>,
    dive: Option<DiveSpec>,
    orbit: Option<OrbitSpec>,
    delay: Option<Amount>,
    open: Option<RunOpen>,
}

/// A listed run's orbit, its durations and its second's action resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OrbitSpec {
    radius: Num,
    lead: Num,
    time: Amount,
    reach: Num,
    sight: Num,
    clear: Num,
    every: Amount,
    speed: Num,
    lag: Amount,
    second: Option<SecondSpec>,
}

/// A listed orbit's second, its action resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SecondSpec {
    action: ActionId,
    spread: Num,
}

/// A listed run's dive, its strafe's action resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DiveSpec {
    start: Num,
    end: Num,
    strafe: Option<StrafeSpec>,
}

/// A listed dive's strafe, its action resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StrafeSpec {
    action: ActionId,
    every: Amount,
    length: Num,
}

/// A listed run's drops, its action resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DropsSpec {
    action: ActionId,
    count: Amount,
    every: Amount,
    door: Option<Amount>,
    reach: Num,
    early: Num,
    tries: Option<Amount>,
    ends: RunEnd,
}

impl Listed for RunEffectData {
    type Set = ListedEffects;

    const KEY: &'static str = "run";

    const STATUS: Status = Status::Runs(ApiVersion::FIRST);

    fn api(_: &mut ApiBuilder<'_>) {}
}

impl ListedEffect for RunEffectData {
    fn needs(&self) -> Option<Capability> {
        Some(Capability::Airfields)
    }

    fn numbers(&self) -> Vec<&Number> {
        let mut numbers = self.durations();
        numbers.extend(self.counts());
        numbers
    }

    fn durations(&self) -> Vec<&Number> {
        let drops = self.drops.iter();
        let times = drops.flat_map(|drops| [Some(&drops.every_ms), drops.door_ms.as_ref()]);
        let strafe = self.dive.iter().filter_map(|dive| dive.strafe.as_ref());
        let orbit = self
            .orbit
            .iter()
            .flat_map(|orbit| [&orbit.time_ms, &orbit.fire.every_ms, &orbit.fire.lag_ms].map(Some));
        times
            .chain(strafe.map(|strafe| Some(&strafe.every_ms)))
            .chain(orbit)
            .chain([self.delay_ms_max.as_ref()])
            .flatten()
            .collect()
    }

    fn counts(&self) -> Vec<&Number> {
        let drops = self.drops.iter();
        let counts = drops.flat_map(|drops| [Some(&drops.count), drops.tries.as_ref()]);
        counts.flatten().collect()
    }

    fn modifier(&self) -> Option<&DeclaredName> {
        None
    }

    fn held(&self) -> Vec<&EffectData> {
        Vec::new()
    }

    fn takes_point(&self) -> bool {
        true
    }

    /// The rules of a run: its type is a unit type of the action's package that flies on wings;
    /// its lead, its spacing, its scatter, its drops' reaches, its dive's start, end and strafe's
    /// length, and its orbit's radius, reach, sight, clearance, speed and spread lie from 0 to the
    /// world's bound, its convergence and its orbit's lead from 0 to 1, and its dive's end below
    /// its start; an orbit is of a run of no drops and no dive; its drops', its strafe's and its
    /// orbit's second's actions are of the package, of the `drop` kind; and its open ground's type
    /// is of the package, and its reach above 0, within the world's bound.
    fn rule(&self, cx: &dyn EffectRuleCx) -> Result<(), BookError> {
        let flying = cx.package_type(&self.unit_type);
        let Some(flying) = flying.filter(|unit| !unit.delivers()) else {
            return Err(cx.unknown(UnitType::NAMES, &self.unit_type));
        };
        let flight = flying.section::<FlightData>();
        if flight.and_then(FlightData::wings).is_none() {
            return Err(cx.at().rule(RunError::Wings(self.unit_type.clone())));
        }
        let within = |meters: Num| Num::ZERO <= meters && meters <= Vec3::BOUND;
        let FormationData {
            spacing,
            converge,
            scatter,
            ..
        } = self.formation;
        let reaches = self
            .drops
            .iter()
            .flat_map(|drops| [drops.reach, drops.early]);
        let dives = self.dive.iter().flat_map(|dive| {
            let length = dive.strafe.as_ref().map(|strafe| strafe.length);
            [Some(dive.start), Some(dive.end), length]
                .into_iter()
                .flatten()
        });
        let orbits = self.orbit.iter().flat_map(|orbit| {
            let OrbitFireData {
                reach,
                sight,
                clear,
                speed,
                ..
            } = orbit.fire;
            let spread = orbit.fire.second.as_ref().map(|second| second.spread);
            [
                Some(orbit.radius),
                Some(reach),
                Some(sight),
                Some(clear),
                Some(speed),
                spread,
            ]
            .into_iter()
            .flatten()
        });
        if ![self.lead, spacing, scatter]
            .into_iter()
            .chain(reaches)
            .chain(dives)
            .chain(orbits)
            .all(within)
        {
            return Err(cx.at().rule(RunError::Reach));
        }
        let share = |share: &Num| (Num::ZERO..=Num::ONE).contains(share);
        if !share(&converge) || self.orbit.as_ref().is_some_and(|orbit| !share(&orbit.lead)) {
            return Err(cx.at().rule(RunError::Converge));
        }
        if self.orbit.is_some() && (self.drops.is_some() || self.dive.is_some()) {
            return Err(cx.at().rule(RunError::Orbit));
        }
        if self
            .dive
            .as_ref()
            .is_some_and(|dive| dive.end >= dive.start)
        {
            return Err(cx.at().rule(RunError::Dive));
        }
        if let Some(open) = &self.open {
            if cx.package_type(&open.unit_type).is_none() {
                return Err(cx.unknown(UnitType::NAMES, &open.unit_type));
            }
            if open.within <= Num::ZERO || open.within > Vec3::BOUND {
                return Err(cx.at().rule(RunError::Open));
            }
        }
        let drops = self.drops.iter().map(|drops| &drops.action);
        let strafe = self.dive.iter().filter_map(|dive| dive.strafe.as_ref());
        let second = self
            .orbit
            .iter()
            .filter_map(|orbit| orbit.fire.second.as_ref());
        let actions = drops
            .chain(strafe.map(|strafe| &strafe.action))
            .chain(second.map(|second| &second.action));
        for action in actions {
            let Some(kind) = cx.package_action(action) else {
                return Err(cx.unknown(ActionId::NAMES, action));
            };
            if kind != ActionKind::Drop {
                return Err(cx.at().rule(RunError::NotDrop(action.clone())));
            }
        }
        Ok(())
    }

    fn resolve(&self, cx: &mut dyn EffectResolveCx) -> Result<Box<dyn ListedSpec>, EffectError> {
        let unit_type = cx.names().try_named::<UnitType>((
            TypeScope::of_package(cx.names().package()),
            self.unit_type.as_str(),
        ))?;
        let drops = match &self.drops {
            Some(drops) => Some(DropsSpec {
                action: cx
                    .names()
                    .try_named::<ActionId>((cx.names().package(), drops.action.as_str()))?,
                count: cx.amount(&drops.count)?,
                every: cx.amount(&drops.every_ms)?,
                door: cx.amount_if(drops.door_ms.as_ref())?,
                reach: drops.reach,
                early: drops.early,
                tries: cx.amount_if(drops.tries.as_ref())?,
                ends: drops.ends,
            }),
            None => None,
        };
        let dive = match &self.dive {
            Some(dive) => Some(DiveSpec {
                start: dive.start,
                end: dive.end,
                strafe: match &dive.strafe {
                    Some(strafe) => Some(StrafeSpec {
                        action: cx.names().try_named::<ActionId>((
                            cx.names().package(),
                            strafe.action.as_str(),
                        ))?,
                        every: cx.amount(&strafe.every_ms)?,
                        length: strafe.length,
                    }),
                    None => None,
                },
            }),
            None => None,
        };
        let orbit = match &self.orbit {
            Some(OrbitData {
                radius,
                lead,
                time_ms,
                fire,
            }) => Some(OrbitSpec {
                radius: *radius,
                lead: *lead,
                time: cx.amount(time_ms)?,
                reach: fire.reach,
                sight: fire.sight,
                clear: fire.clear,
                every: cx.amount(&fire.every_ms)?,
                speed: fire.speed,
                lag: cx.amount(&fire.lag_ms)?,
                second: match &fire.second {
                    Some(SecondData { action, spread }) => Some(SecondSpec {
                        action: cx
                            .names()
                            .try_named::<ActionId>((cx.names().package(), action.as_str()))?,
                        spread: *spread,
                    }),
                    None => None,
                },
            }),
            None => None,
        };
        Ok(Box::new(RunEffectSpec {
            unit_type,
            edge: self.edge,
            lead: self.lead,
            formation: self.formation,
            drops,
            dive,
            orbit,
            delay: cx.amount_if(self.delay_ms_max.as_ref())?,
            open: match &self.open {
                Some(open) => Some(RunOpen {
                    unit_type: cx.names().try_named::<UnitType>((
                        TypeScope::of_package(cx.names().package()),
                        open.unit_type.as_str(),
                    ))?,
                    within: Distance::new(open.within)
                        .expect("the rule refuses a reach of 0 or less"),
                }),
                None => None,
            },
        }))
    }
}

impl ListedSpec for RunEffectSpec {
    /// Queues the run from where the acting unit stands toward the point the list reached, or the
    /// unit it applies to, for the caster's allegiance as its action began, its drops at the call's
    /// rank, and each aircraft's stable id and draws from the acting unit's sequence in the
    /// formation's order: for each but the lead, of a scatter, a distance within it and a
    /// direction, then, of a delay, its wait, from none to the delay, as `DeliverPayloadNugget`
    /// draws them. None for an acting unit gone, which has no place to fly from, as a spawn to the
    /// source of a caster gone spawns nothing.
    fn queue(&self, at: ListedAt, frame: &mut Frame, view: &View) -> Result<(), CallError> {
        let Some(source) = frame.running().acting().and_then(|id| view.row(id)) else {
            return Ok(());
        };
        let target = match (at.to, at.reached) {
            (EffectTo::Reached, ActionTarget::Point(point)) => point,
            _ => {
                view.row(at.unit())
                    .expect("a list reaches a unit the view holds")
                    .position
            }
        };
        let side = frame
            .running()
            .allegiance()
            .expect("an action's list runs for its caster's allegiance");
        let rate = view.rate();
        let drops = self.drops.map(|drops| RunDrops {
            action: drops.action,
            rank: frame.running().rank(),
            count: Self::whole(drops.count, frame),
            every: drops.every.duration(frame, rate),
            door: drops
                .door
                .map_or(Ticks::ONE, |door| door.duration(frame, rate)),
            reach: drops.reach,
            early: drops.early,
            tries: drops.tries.map_or(0, |tries| Self::whole(tries, frame)),
            ends: drops.ends,
        });
        let dive = self.dive.map(|dive| DivePlan {
            start: dive.start,
            end: dive.end,
            strafe: dive.strafe.map(|strafe| RunStrafe {
                action: strafe.action,
                rank: frame.running().rank(),
                every: strafe.every.duration(frame, rate),
                length: strafe.length,
            }),
        });
        let hz = NonZeroI64::from(rate.hz()).get();
        let orbit = self.orbit.map(|orbit| OrbitPlan {
            radius: orbit.radius,
            lead: orbit.lead,
            time: orbit.time.duration(frame, rate),
            fire: FirePlan {
                reach: orbit.reach,
                sight: orbit.sight,
                clear: orbit.clear,
                every: orbit.every.duration(frame, rate),
                step: orbit
                    .speed
                    .checked_div_int(hz, Rounding::NearestEven)
                    .expect("a speed over a rate above 0 fits"),
                lag: orbit.lag.duration(frame, rate),
                second: orbit.second.map(|second| SecondPlan {
                    action: second.action,
                    rank: frame.running().rank(),
                    spread: second.spread,
                }),
            },
        });
        let delay = self.delay.map(|delay| {
            let ms = u64::try_from(delay.number(frame).floor());
            let ms = ms.expect("a duration's book holds it not negative");
            rate.ticks(ms)
                .expect("a duration's book holds it within a u32 of milliseconds")
        });
        let scatter = self.formation.scatter;
        let draws = (0..self.formation.count.get())
            .map(|index| {
                let id = frame.take_id();
                let call = frame
                    .extension_mut::<ScriptCall>()
                    .expect("a call that queues effects draws");
                let scatter = if index > 0 && scatter > Num::ZERO {
                    let distance = call.fraction() * scatter;
                    let turn = SinCos::of_degrees(call.fraction() * Num::int(360));
                    [distance * turn.cos, -(distance * turn.sin)]
                } else {
                    [Num::ZERO; 2]
                };
                let wait = delay.map_or(Ticks::ZERO, |delay| {
                    let choices = usize::try_from(delay.get() + 1)
                        .ok()
                        .and_then(NonZeroUsize::new)
                        .expect("a delay of a u32 of milliseconds counts its ticks in a usize");
                    let wait = u64::try_from(call.pick(choices));
                    Ticks::new(wait.expect("a pick below a usize count fits a u64"))
                });
                RunDraw { id, wait, scatter }
            })
            .collect();
        frame.queue(AirfieldsEffect::Run {
            unit_type: self.unit_type,
            edge: self.edge,
            lead: self.lead,
            formation: self.formation,
            side,
            source: source.position,
            target,
            drops,
            dive,
            orbit,
            draws,
            open: self.open,
        });
        Ok(())
    }
}

impl RunEffectSpec {
    /// `amount`, a count the load holds whole within a `u32`, in `frame`.
    fn whole(amount: Amount, frame: &Frame) -> u32 {
        let count = amount.number(frame).floor();
        u32::try_from(count).expect("a count's book holds it whole within a u32")
    }
}
