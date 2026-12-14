use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_values::{TimeTooLarge, UnitType};

use crate::driven_data::DrivenData;

/// A unit type's `driven` as a match reads it, package data and not state
/// (04-capabilities/production.md, A tied unit may be driven): the ticks from its unit's spawn
/// before it first goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrivenSpec {
    pub delay: Ticks,
}

impl PerId<UnitType> for DrivenSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl DrivenSpec {
    /// The `driven` of each unit type that stands; an error for a delay too long to count in
    /// ticks.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let rate = cx.rate();
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(&DrivenData { delay_ms }) = unit.data.section::<DrivenData>() else {
                continue;
            };
            let delay = rate
                .ticks(delay_ms)
                .ok_or_else(|| unit.at().rule(TimeTooLarge))?;
            book.set(unit.unit_type, Self { delay });
        }
        Ok(book.build())
    }
}
