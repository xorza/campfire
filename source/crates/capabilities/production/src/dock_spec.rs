use std::num::NonZeroU32;

use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_math::Distance;
use campfire_names::Filter;
use campfire_units::{MoveStep, UnitTypes};
use campfire_values::UnitType;

use crate::dock_data::DockData;
use crate::docker::Docker;
use crate::frame_point::FramePoint;

/// A unit type's `dock` as a match reads it, package data and not state
/// (04-capabilities/production.md, A dock mends one unit at a time): the units it takes, the
/// milliseconds over which it heals one, how near a unit comes to its point, and that point, its
/// body for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DockSpec {
    pub filter: Filter,
    pub ms: NonZeroU32,
    pub reach: Distance,
    pub point: Option<FramePoint>,
}

impl PerId<UnitType> for DockSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl DockSpec {
    /// The `dock` of each unit type that stands, its filter among the match's tags; an error for
    /// a tag the match does not have.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<DockData>() else {
                continue;
            };
            let at = BookPlace::UnitType(unit.place());
            let filter = Filter::resolve(&data.filter, tags)
                .map_err(|name| BookError::unknown(unit.package, at, name))?;
            let spec = Self {
                filter,
                ms: data.ms,
                reach: data.reach,
                point: data.point,
            };
            book.set(unit.unit_type, spec);
        }
        Ok(book.build())
    }

    /// The dockers of a match of docks: each unit type that stands and walks, as a unit comes to
    /// a dock on its own, and none in a match of no dock.
    pub fn dockers(cx: &BookCx<'_>) -> Result<ById<UnitType, Docker>, BookError> {
        let docks = cx.book::<ById<UnitType, Self>>()?;
        let steps = cx.book::<ById<UnitType, MoveStep>>()?;
        let mut book = ByIdBuilder::default();
        if !docks.is_empty() {
            for unit in cx.standing() {
                if steps.get(unit.unit_type).is_some() {
                    book.set(unit.unit_type, Docker::default());
                }
            }
        }
        Ok(book.build())
    }
}
