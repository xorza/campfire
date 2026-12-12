use campfire_actions::ActionBook;
use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_math::Distance;
use campfire_names::{Filter, UnknownName};
use campfire_units::UnitTypes;
use campfire_values::{ActionId, Named, UnitType};

use crate::pickup_data::PickupData;

/// A pickup type as a match reads it, package data and not state: the action of the `pickup`
/// kind its taker runs at it, the units that may take it, and how near their bodies come to take
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickupSpec {
    pub action: ActionId,
    pub takers: Filter,
    pub radius: Distance,
}

impl PerId<UnitType> for PickupSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl PickupSpec {
    /// The pickup of each type that stands, its action among its package's and its takers among
    /// the match's tags; an error for a name the package or the match does not have.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let actions = cx.book::<ActionBook>()?;
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<PickupData>() else {
                continue;
            };
            let spec = || {
                let action = actions.names().named((unit.package, data.action.as_str()));
                let action =
                    action.ok_or_else(|| UnknownName::new(ActionId::NAMES, &data.action))?;
                Ok(Self {
                    action,
                    takers: Filter::resolve(&data.takers, tags)?,
                    radius: data.radius,
                })
            };
            let at = || BookPlace::UnitType(unit.place());
            let spec = spec().map_err(|name| BookError::unknown(unit.package, at(), name))?;
            book.set(unit.unit_type, spec);
        }
        Ok(book.build())
    }
}
