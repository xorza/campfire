use campfire_actions::ActionSlots;
use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_values::{ActionId, Named, TimeTooLarge, TypeScope, UnitType, UnknownName};

use crate::book_builders;
use crate::build_book::BuildBook;
use crate::error::ProductionDataError;
use crate::rebuild_data::RebuildData;

/// A unit type's `rebuild` as a match reads it, package data and not state
/// (04-capabilities/production.md, A hole rebuilds its building): the type it rebuilds, its
/// builder's type, the slot of the builder's build of that type and its action, and the ticks its
/// builder waits, rounded up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RebuildSpec {
    pub unit_type: UnitType,
    pub builder: UnitType,
    pub slot: u8,
    pub action: ActionId,
    pub delay: Ticks,
}

impl PerId<UnitType> for RebuildSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl RebuildSpec {
    /// The `rebuild` of each unit type that stands; an error for a type its package does not
    /// have, a builder as `leaving` refuses one, a builder whose slots hold no build of the type,
    /// and a delay too long to count in ticks.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let rate = cx.rate();
        let slots = cx.book::<ById<UnitType, ActionSlots>>()?;
        let builds = cx.book::<BuildBook>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<RebuildData>() else {
                continue;
            };
            let scope = TypeScope::of_package(unit.package);
            let unit_type = cx.type_named(scope, data.unit_type.as_str());
            let unit_type = unit_type.ok_or_else(|| {
                let name = UnknownName::new(UnitType::NAMES, &data.unit_type);
                unit.at().unknown(name)
            })?;
            let builder = book_builders::leaving(cx, unit, &data.builder)?;
            let built = slots.get(builder).and_then(|slots| {
                slots.indexed().find_map(|(slot, held)| {
                    let action = held.action?;
                    let spec = builds.of(action)?;
                    (spec.unit_type == unit_type).then_some((slot, action))
                })
            });
            let (slot, action) =
                built.ok_or_else(|| unit.at().rule(ProductionDataError::RebuildUnbuilt))?;
            let delay = rate
                .ticks(data.delay_ms.into())
                .ok_or_else(|| unit.at().rule(TimeTooLarge))?;
            let spec = Self {
                unit_type,
                builder,
                slot,
                action,
                delay,
            };
            book.set(unit.unit_type, spec);
        }
        Ok(book.build())
    }
}
