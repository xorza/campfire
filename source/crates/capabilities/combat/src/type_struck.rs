use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_names::UnknownName;
use campfire_stats::{ModifierAppliers, ModifierBook, Way};
use campfire_values::{ModifierId, Named, UnitType};

use crate::combat_data::CombatData;

/// The modifier of a unit type's `combat.struck`, of its package, that each damage that takes its
/// life applies to it from no source beside the mode's (04-capabilities/combat.md, A type may hold
/// its own struck modifier). Package data, not state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeStruck(pub ModifierId);

impl PerId<UnitType> for TypeStruck {
    const SCRIPTS_ONLY: bool = false;
}

impl TypeStruck {
    /// The struck modifier of each unit type that stands with a `combat.struck`; an error for a
    /// modifier its package does not have.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let modifiers = cx.book::<ModifierBook>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(struck) = unit
                .data
                .section::<CombatData>()
                .and_then(|data| data.struck.as_ref())
            else {
                continue;
            };
            let modifier = modifiers.names().named((unit.package, struck.as_str()));
            let modifier = modifier.ok_or_else(|| {
                let at = BookPlace::UnitType(unit.place());
                BookError::unknown(
                    unit.package,
                    at,
                    UnknownName::new(ModifierId::NAMES, struck),
                )
            })?;
            book.set(unit.unit_type, Self(modifier));
        }
        Ok(book.build())
    }

    /// Adds that each type's struck modifier is applied by no action, as a damage applies it; an
    /// error for a modifier its package does not have comes with its book.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder and an extension take the build's signature"
    )]
    pub(crate) fn applied_ways(
        cx: &BookCx<'_>,
        appliers: &mut ModifierAppliers,
    ) -> Result<(), BookError> {
        for unit in cx.standing() {
            let combat = unit.data.section::<CombatData>();
            if let Some(struck) = combat.and_then(|combat| combat.struck.as_ref()) {
                appliers.apply(unit.package, struck.as_str(), Way::NoAction);
            }
        }
        Ok(())
    }
}
