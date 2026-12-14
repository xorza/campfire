use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::Num;
use campfire_names::{Filter, Filters, TagNames};
use campfire_sim::MatchRate;
use campfire_units::UnitTypes;
use campfire_values::{TimeTooLarge, UnitType};

use crate::breaks::Breaks;
use crate::error::StealthDataError;
use crate::stealth_data::StealthData;

/// A unit type's stealth as a match runs it, package data and not state: the ticks no break may
/// hold before its unit hides, the breaks, the farthest a step of the `move` break goes in a tick,
/// in meters, and the tags its unit holds to hide (04-capabilities/vision.md, A type may hide); and
/// whether its first rider's delay, breaks and tags rule it while one rides
/// (04-capabilities/vision.md, A container may hide as its rider does).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stealth {
    pub delay: Ticks,
    pub breaks: Breaks,
    pub step_max: Num,
    pub requires: Filters,
    pub rider: bool,
}

impl PerId<UnitType> for Stealth {
    const SCRIPTS_ONLY: bool = false;
}

impl Stealth {
    /// The stealth of `data`: its delay in ticks at `rate`, rounded up, its step a tick at `rate`,
    /// and the tags it requires among `tags`; an error for a delay too long to count in ticks, or
    /// a tag the match does not have.
    pub fn of(
        data: &StealthData,
        tags: &TagNames,
        rate: MatchRate,
    ) -> Result<Self, StealthDataError> {
        let hz = Num::from(rate.hz().get());
        Ok(Self {
            delay: rate.ticks(data.delay_ms).ok_or(TimeTooLarge)?,
            breaks: data.breaks.iter().copied().collect(),
            step_max: data.speed_max.map_or(Num::ZERO, |speed| speed.get() / hz),
            requires: data
                .requires
                .iter()
                .map(|filter| Filter::resolve(filter.filter(), tags))
                .collect::<Result<_, _>>()?,
            rider: data.rider,
        })
    }

    /// The stealth of each unit type with a `stealth` section, as `of` makes it at the match's
    /// rate and among its tags.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut book = ByIdBuilder::default();
        for unit in cx.types() {
            let Some(data) = unit.data.section::<StealthData>() else {
                continue;
            };
            let stealth = Self::of(data, tags, cx.rate()).map_err(|error| match error {
                StealthDataError::Time(error) => unit.at().rule(error),
                StealthDataError::Unknown(name) => unit.at().unknown(name),
            })?;
            book.set(unit.unit_type, stealth);
        }
        Ok(book.build())
    }
}

#[cfg(test)]
mod tests;
