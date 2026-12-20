use campfire_actions::{ActionBook, ActionSlots};
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::{Distance, Num, Rounding};
use campfire_navigation::Walker;
use campfire_values::UnitType;
use campfire_vision::Watch;

use crate::error::RetaliationError;
use crate::retaliate_data::RetaliateData;

/// A unit type's `retaliate` as a match runs it: the ratios of its unit's watch, each at least 0,
/// from where its unit stood past which it gives up a chase, and past which the target lies when
/// it does (04-capabilities/control.md, A retaliation's target is chased to its leash;
/// 04-capabilities/control.md, A retaliation's bounds scale its unit's watch).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retaliate {
    pub(crate) leash: Num,
    pub(crate) reach: Num,
}

/// A retaliation's bounds round where its unit stood, in meters: past its leash its unit gives up
/// the chase, and past its reach the target does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RetaliateBounds {
    pub(crate) leash: Distance,
    pub(crate) reach: Distance,
}

impl PerId<UnitType> for Retaliate {
    const SCRIPTS_ONLY: bool = false;
}

impl Retaliate {
    /// The bounds of a retaliation of a unit of `watch`, the ratios of it, each rounded down.
    pub(crate) fn bounds(self, watch: Num) -> RetaliateBounds {
        let of = |ratio: Num| {
            let range = watch.saturating_mul(ratio, Rounding::Floor);
            Distance::new(range).expect("a watch and a ratio of at least 0")
        };
        RetaliateBounds {
            leash: of(self.leash),
            reach: of(self.reach),
        }
    }

    /// The `retaliate` of each unit type that stands and declares one; an error for a negative
    /// ratio, or a type of no weapon, that does not walk, as an immobile object does not answer,
    /// or of no watch, whose bounds would hold none.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let actions = cx.book::<ActionBook>()?;
        let slots = cx.book::<ById<UnitType, ActionSlots>>()?;
        let walkers = cx.book::<ById<UnitType, Walker>>()?;
        let watches = cx.book_if::<ById<UnitType, Watch>>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<RetaliateData>() else {
                continue;
            };
            let rule = |error| unit.at().rule(error);
            if data.leash < Num::ZERO || data.reach < Num::ZERO {
                return Err(rule(RetaliationError::Negative));
            }
            let held = slots.get(unit.unit_type);
            if held.is_none_or(|held| !held.holds_weapon(actions)) {
                return Err(rule(RetaliationError::NoWeapon));
            }
            if walkers.get(unit.unit_type).is_none() {
                return Err(rule(RetaliationError::NoWalk));
            }
            if watches.is_none_or(|watches| watches.get(unit.unit_type).is_none()) {
                return Err(rule(RetaliationError::NoWatch));
            }
            let retaliate = Self {
                leash: data.leash,
                reach: data.reach,
            };
            book.set(unit.unit_type, retaliate);
        }
        Ok(book.build())
    }
}
