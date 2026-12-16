use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId, Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_units::MoveStep;
use campfire_values::UnitType;
use serde::{Deserialize, Serialize};

use crate::error::WanderError;
use crate::wander_range::WanderRange;

/// A unit type's `wander` (04-capabilities/control.md, A unit may wander): each idle unit of it
/// walks to its place plus an offset drawn on `x` from its `x` range and on `z` from its `z` range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WanderData {
    pub x: WanderRange,
    pub z: WanderRange,
}

impl WanderData {
    /// The wander of each unit type that stands with a `wander`; an error for a type that does not
    /// walk.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let steps = cx.book::<ById<UnitType, MoveStep>>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(&wander) = unit.data.section::<Self>() else {
                continue;
            };
            if steps.get(unit.unit_type).is_none() {
                return Err(unit.at().rule(WanderError::NoWalk));
            }
            book.set(unit.unit_type, wander);
        }
        Ok(book.build())
    }
}

impl PerId<UnitType> for WanderData {
    const SCRIPTS_ONLY: bool = false;
}

impl DataSection for WanderData {
    const TABLE: DataTable = DataTable::new("A unit type's `wander`");
}

impl Section for WanderData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "wander";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
