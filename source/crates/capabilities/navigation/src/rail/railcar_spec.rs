use std::num::NonZeroI64;

use campfire_actions::{ActionBook, ActionKind, ActionsData};
use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::{Num, Rounding, Vec3};
use campfire_names::Filter;
use campfire_sim::MatchRate;
use campfire_units::{BodyForm, MoveStep, UnitTypes};
use campfire_values::{ActionId, TagSet, UnitType};

use crate::error::{CrushError, NavigationDataError};
use crate::rail::railcar_data::{RailEngineData, RailcarData};

/// A railcar's type as a match reads it, package data and not state: its length, its box's width;
/// the share of its step it loses each tick as it coasts; the step under which it stands; its
/// engine; and its strikes, each of one filter, in their order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailcarSpec {
    pub length: Num,
    pub friction: Num,
    pub rest: Num,
    pub engine: Option<RailEngineSpec>,
    pub strikes: Vec<RailStrikeSpec>,
}

/// An engine's drive: its steps a tick, its shares a tick, and its wait at a stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RailEngineSpec {
    pub top: Num,
    pub gain: Num,
    pub growth: Num,
    pub start: Num,
    pub braking: Num,
    pub wait: Ticks,
    pub leaves: Option<Filter>,
}

/// What a railcar strikes at a step of `step` or more, and by which action of its package.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RailStrikeSpec {
    pub units: Filter,
    pub step: Num,
    pub action: ActionId,
}

impl RailcarSpec {
    /// The railcar of each type that stands with a `railcar` section, at the match's rate; an
    /// error for a type that walks or whose body is no box, for numbers that make no drive, and
    /// for an action or a tag the package or the match does not have.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let rate = cx.rate();
        let bodies = cx.book::<ById<UnitType, BodyForm>>()?;
        let steps = cx.book::<ById<UnitType, MoveStep>>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<RailcarData>() else {
                continue;
            };
            let body = bodies.get(unit.unit_type);
            let size = body.and_then(|body| body.shape().box_size());
            let size = size.filter(|_| steps.get(unit.unit_type).is_none());
            let [length, _] =
                size.ok_or_else(|| unit.at().rule(NavigationDataError::RailcarNotBox))?;
            let broken = || unit.at().rule(NavigationDataError::RailcarDrive);
            let step = |speed| Self::step(speed, rate).ok_or_else(broken);
            let share = |share: Num| {
                let holds = (Num::ZERO..=Num::ONE).contains(&share);
                holds.then_some(share).ok_or_else(broken)
            };
            let tags = cx.fact::<UnitTypes>()?.tags();
            let engine = data
                .engine
                .as_ref()
                .map(|engine| {
                    let leaves = engine.leaves.as_ref();
                    let leaves = leaves.map(|leaves| Filter::resolve(leaves.filter(), tags));
                    let leaves = leaves.transpose().map_err(|name| unit.at().unknown(name))?;
                    RailEngineSpec::of(engine, leaves, rate).ok_or_else(broken)
                })
                .transpose()?;
            let mut strikes = Vec::new();
            for strike in &data.strikes {
                let actions = cx.book::<ActionBook>()?;
                let action = (actions.names()).try_named((unit.package, strike.action.as_str()));
                let action = action.map_err(|name| unit.at().unknown(name))?;
                let step = step(strike.speed)?;
                for units in &strike.units {
                    let units = Filter::resolve(units, tags);
                    strikes.push(RailStrikeSpec {
                        units: units.map_err(|name| unit.at().unknown(name))?,
                        step,
                        action,
                    });
                }
            }
            let rest = step(data.rest_speed)?;
            if rest == Num::ZERO {
                return Err(broken());
            }
            let spec = Self {
                length,
                friction: share(data.friction)?,
                rest,
                engine,
                strikes,
            };
            book.set(unit.unit_type, spec);
        }
        Ok(book.build())
    }

    /// The rule of the strikes: each names an action of its package of the `crush` kind, as a
    /// `crush` section's is. A name the package does not have is the books' problem.
    pub(crate) fn rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        for unit in cx.types() {
            let railcar = unit.data.section::<RailcarData>();
            for strike in railcar.iter().flat_map(|railcar| &railcar.strikes) {
                let kind = ActionsData::kind_of(cx, unit.package, &strike.action);
                if kind.is_some_and(|kind| kind != ActionKind::Crush) {
                    let problem = CrushError::NotCrush(strike.action.clone());
                    return Err(unit.at().rule(problem));
                }
            }
        }
        Ok(())
    }

    /// The step a tick of `speed` meters a second at `rate`, rounded once; none below 0 or past
    /// the world's bound.
    fn step(speed: Num, rate: MatchRate) -> Option<Num> {
        let hz = NonZeroI64::from(rate.hz()).get();
        let step = speed.checked_div_int(hz, Rounding::NearestEven);
        step.filter(|step| (Num::ZERO..=Vec3::BOUND).contains(step))
    }
}

impl RailEngineSpec {
    /// The engine of `data` at `rate`, which leaves a stop by `leaves`; none for a top speed or an
    /// acceleration of no step, one that never reaches it, or a braking of no share, one that
    /// never ends.
    fn of(data: &RailEngineData, leaves: Option<Filter>, rate: MatchRate) -> Option<Self> {
        let hz = NonZeroI64::from(rate.hz()).get();
        let gain = data
            .acceleration
            .checked_div_int(hz * hz, Rounding::NearestEven)?;
        let steps = |step: Num| step > Num::ZERO && step <= Vec3::BOUND;
        let top = RailcarSpec::step(data.speed, rate)?;
        let holds = steps(top)
            && steps(gain)
            && (Num::ZERO..=Num::ONE).contains(&data.growth)
            && data.braking > Num::ZERO
            && data.braking <= Num::ONE;
        let wait = rate
            .ticks(u64::from(data.wait_ms))
            .expect("a time of a u32 of milliseconds fits the ticks");
        let start = RailcarSpec::step(data.start_speed, rate)?.min(top);
        holds.then_some(Self {
            top,
            gain,
            growth: data.growth,
            start,
            braking: data.braking,
            wait,
            leaves,
        })
    }

    /// Whether an engine of `tags` may leave a stop.
    pub(crate) fn leaves(&self, tags: TagSet) -> bool {
        self.leaves.is_none_or(|leaves| leaves.selects_tags(tags))
    }
}

impl PerId<UnitType> for RailcarSpec {
    const SCRIPTS_ONLY: bool = false;
}
