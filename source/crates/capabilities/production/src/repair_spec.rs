use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_math::Distance;
use campfire_names::Filters;
use campfire_units::UnitTypes;
use campfire_values::{TimeTooLarge, UnitType};

use crate::repair_data::{RepairData, RepairRate};

/// A unit type's `repair` as a match reads it, package data and not state
/// (04-capabilities/production.md, Repair is a builder's own): what it heals a second, the units it
/// repairs, how near it comes to its target's body, and its search
/// as it stands idle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairSpec {
    pub rate: RepairRate,
    pub targets: Filters,
    pub reach: Distance,
    pub idle: Option<RepairIdle>,
}

/// A repairer's idle search, its time in whole ticks, at least one (04-capabilities/production.md,
/// An idle builder repairs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepairIdle {
    pub wait: Ticks,
    pub range: Distance,
}

impl PerId<UnitType> for RepairSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl RepairSpec {
    /// The `repair` of each unit type that stands, its targets among the match's tags; an error
    /// for a tag the match does not have, or an idle time too long to count in ticks.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<RepairData>() else {
                continue;
            };
            let at = || BookPlace::UnitType(unit.place());
            let targets = Filters::resolve(&data.targets, tags)
                .map_err(|name| BookError::unknown(unit.package, at(), name))?;
            let idle = data.idle.map(|idle| {
                let wait = cx.rate().ticks(u64::from(idle.ms));
                let wait = wait.ok_or_else(|| BookError::rule(unit.package, at(), TimeTooLarge))?;
                Ok(RepairIdle {
                    // A search each tick at the least, as a time of none would search again
                    // within the tick it found none.
                    wait: wait.max(Ticks::new(1)),
                    range: idle.range,
                })
            });
            let rate = data
                .rate()
                .map_err(|problem| BookError::rule(unit.package, at(), problem))?;
            let spec = Self {
                rate,
                targets,
                reach: data.reach,
                idle: idle.transpose()?,
            };
            book.set(unit.unit_type, spec);
        }
        Ok(book.build())
    }
}
