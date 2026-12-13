use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_names::UnknownName;
use campfire_stats::{ModifierAppliers, ModifierBook, Way};
use campfire_values::{ModifierId, Named, TimeTooLarge, UnitType};

use crate::combat_data::CombatData;
use crate::error::DeployError;

/// A unit type's deploy as a match reads it: the ticks its unpack and its pack take, and the
/// modifier its unit holds from its unpack to the end of its pack (04-capabilities/combat.md, A
/// type may deploy to attack). Package data, not state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deploy {
    pub unpack: Ticks,
    pub pack: Ticks,
    pub modifier: ModifierId,
}

impl PerId<UnitType> for Deploy {
    const SCRIPTS_ONLY: bool = false;
}

impl Deploy {
    /// The deploy of each unit type that stands with a `combat.deploy`, of a modifier of its
    /// package, its times at the match's rate; an error for a modifier its package does not have
    /// or a time too large to count in ticks.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let modifiers = cx.book::<ModifierBook>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let combat = unit.data.section::<CombatData>();
            let Some(data) = combat.and_then(|combat| combat.deploy.as_ref()) else {
                continue;
            };
            let at = || BookPlace::UnitType(unit.place());
            let modifier = modifiers
                .names()
                .named((unit.package, data.modifier.as_str()));
            let modifier = modifier.ok_or_else(|| {
                let unknown = UnknownName::new(ModifierId::NAMES, &data.modifier);
                BookError::unknown(unit.package, at(), unknown)
            })?;
            let ticks = |ms| {
                cx.rate().ticks(ms).ok_or_else(|| {
                    BookError::rule(unit.package, at(), DeployError::from(TimeTooLarge))
                })
            };
            let deploy = Self {
                unpack: ticks(data.unpack_ms)?,
                pack: ticks(data.pack_ms)?,
                modifier,
            };
            book.set(unit.unit_type, deploy);
        }
        Ok(book.build())
    }

    /// Adds that each type's deploy modifier is applied by no action, as its deploy holds it; an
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
            if let Some(deploy) = combat.and_then(|combat| combat.deploy.as_ref()) {
                appliers.apply(unit.package, deploy.modifier.as_str(), Way::NoAction);
            }
        }
        Ok(())
    }
}
