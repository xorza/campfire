use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_math::{Num, Rounding, Vec3};
use campfire_production::{FramePoint, ProductionData};
use campfire_values::UnitType;

use crate::airfield_data::{AirfieldData, AirfieldPlace, RunwayData};
use crate::error::AirfieldDataError;

/// A unit type's airfield as a tick reads it, its numbers checked
/// (04-capabilities/airfields.md, An airfield's numbers are checked at the load): its places and
/// its runways as its section gives them, each runway with its approach, the height in meters its
/// jets climb out to and land from there, and the life a second it heals each unit that rests at
/// it, more than 0, none for none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AirfieldSpec {
    pub places: Box<[AirfieldPlace]>,
    pub runways: Box<[RunwaySpec]>,
    pub approach_height: Num,
    pub heal: Option<Num>,
}

/// A runway, from the point a takeoff rolls from to the point it lifts at, and its approach
/// past that end, each in its airfield's frame (04-capabilities/airfields.md, A jet takes off as
/// a jet).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunwaySpec {
    pub start: FramePoint,
    pub end: FramePoint,
    pub approach: FramePoint,
}

impl AirfieldSpec {
    /// The airfield of each unit type that stands with an `airfield` section; an error for one
    /// that `of` refuses.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<AirfieldData>() else {
                continue;
            };
            let places = unit
                .data
                .section::<ProductionData>()
                .map_or(0, |production| production.places.len());
            let spec = Self::of(data, places).map_err(|problem| {
                BookError::rule(unit.package, BookPlace::UnitType(unit.place()), problem)
            })?;
            book.set(unit.unit_type, spec);
        }
        Ok(book.build())
    }

    /// The airfield `data` gives a type of `places` production places; an error for one whose
    /// places are not as many, that names a runway it does not have, whose approach lies below
    /// the ground, above the world's bound or, for one of its runways, past a frame's bound, or
    /// that heals no life.
    pub fn of(data: &AirfieldData, places: usize) -> Result<Self, AirfieldDataError> {
        if data.places.len() != places {
            return Err(AirfieldDataError::Places);
        }
        let runways = data.runways.len();
        if data
            .places
            .iter()
            .any(|place| usize::from(place.runway) >= runways)
        {
            return Err(AirfieldDataError::Runway);
        }
        let approach = data.approach;
        if !(Num::ZERO..=Vec3::BOUND).contains(&approach.height) || approach.past < Num::ZERO {
            return Err(AirfieldDataError::Approach);
        }
        if data.heal.is_some_and(|heal| heal <= Num::ZERO) {
            return Err(AirfieldDataError::Heal);
        }
        let runways = data
            .runways
            .iter()
            .map(|&runway| RunwaySpec::of(runway, approach.past))
            .collect::<Option<_>>()
            .ok_or(AirfieldDataError::Approach)?;
        Ok(Self {
            places: data.places.as_slice().into(),
            runways,
            approach_height: approach.height,
            heal: data.heal,
        })
    }
}

impl RunwaySpec {
    /// `runway` with its approach, past its end by the share `past` of its length, each
    /// coordinate rounded once; `None` for an approach past a frame's bound.
    fn of(runway: RunwayData, past: Num) -> Option<Self> {
        let RunwayData { start, end } = runway;
        let ([start_x, start_z], [end_x, end_z]) = (start.get(), end.get());
        let beyond = |start: Num, end: Num| {
            end.checked_add((end - start).checked_mul(past, Rounding::NearestEven)?)
        };
        let approach = FramePoint::new([beyond(start_x, end_x)?, beyond(start_z, end_z)?])?;
        Some(Self {
            start,
            end,
            approach,
        })
    }
}

impl PerId<UnitType> for AirfieldSpec {
    const SCRIPTS_ONLY: bool = false;
}

#[cfg(test)]
mod tests;
