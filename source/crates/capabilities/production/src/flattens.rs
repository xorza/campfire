use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_units::{CollisionData, VariationsData};
use campfire_values::UnitType;

use crate::error::ProductionDataError;
use crate::flattens_data::FlattensData;

/// A unit type whose sites flatten the ground under them, as its `flattens` says, package data and
/// not state (04-capabilities/00-overview.md, A building flattens the ground under it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flattens;

impl PerId<UnitType> for Flattens {
    const SCRIPTS_ONLY: bool = false;
}

impl Flattens {
    /// Each unit type that stands whose `flattens` is true; an error for one of no body, a
    /// `collision` or `variations`, whose ground it would flatten.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            if unit.data.section::<FlattensData>() != Some(&FlattensData(true)) {
                continue;
            }
            let data = &unit.data;
            if data.section::<CollisionData>().is_none()
                && data.section::<VariationsData>().is_none()
            {
                return Err(unit.at().rule(ProductionDataError::NoBody));
            }
            book.set(unit.unit_type, Self);
        }
        Ok(book.build())
    }
}
