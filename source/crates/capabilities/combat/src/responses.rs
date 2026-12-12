use std::slice;

use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_math::Num;
use campfire_names::UnknownName;
use campfire_stats::{ModifierAppliers, ModifierBook, Way};
use campfire_values::{DamageKind, ModifierId, Named, UnitType};

use crate::combat_data::CombatData;
use crate::error::ResponseError;
use crate::response_data::ResponseData;

/// The responses of a unit type, in the order its `combat.responses` names them
/// (streams-fire-and-poison.md, A type answers the damage it takes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Responses(Box<[Response]>);

/// A response: the damage kinds it answers, the life their damage takes before it answers, the
/// ticks with no such damage after which that limit is whole again, and the modifiers it applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub kinds: Box<[DamageKind]>,
    pub limit: Num,
    pub window: Ticks,
    pub modifiers: Box<[ModifierId]>,
}

impl PerId<UnitType> for Responses {
    const SCRIPTS_ONLY: bool = false;
}

impl FromIterator<Response> for Responses {
    fn from_iter<I: IntoIterator<Item = Response>>(responses: I) -> Self {
        Self(responses.into_iter().collect())
    }
}

impl<const N: usize> From<[Response; N]> for Responses {
    fn from(responses: [Response; N]) -> Self {
        Self::from_iter(responses)
    }
}

impl<'a> IntoIterator for &'a Responses {
    type Item = &'a Response;
    type IntoIter = slice::Iter<'a, Response>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl Responses {
    pub fn iter(&self) -> slice::Iter<'_, Response> {
        self.0.iter()
    }

    pub const fn len(&self) -> usize {
        self.0.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The responses of each unit type that stands with a `combat.responses`, each of damage kinds
    /// the mode declares and modifiers of its type's package; an error for a name neither has, or
    /// a limit below 0.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let modifiers = cx.book::<ModifierBook>()?;
        let kinds = cx.names_if::<DamageKind>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<CombatData>() else {
                continue;
            };
            if data.responses.is_empty() {
                continue;
            }
            let at = || BookPlace::UnitType(unit.place());
            let unknown = |unknown| BookError::unknown(unit.package, at(), unknown);
            let response = |data: &ResponseData| {
                if data.limit < Num::ZERO {
                    return Err(BookError::rule(unit.package, at(), ResponseError::Negative));
                }
                let kinds = data.kinds.iter().map(|kind| {
                    let named = kinds.and_then(|kinds| kinds.named(kind.as_str()));
                    named.ok_or_else(|| unknown(UnknownName::new(DamageKind::NAMES, kind)))
                });
                let modifiers = data.modifiers.iter().map(|modifier| {
                    let named = modifiers.names().named((unit.package, modifier.as_str()));
                    named.ok_or_else(|| unknown(UnknownName::new(ModifierId::NAMES, modifier)))
                });
                Ok(Response {
                    kinds: kinds.collect::<Result<_, _>>()?,
                    limit: data.limit,
                    window: cx.rate().window(data.window_ms),
                    modifiers: modifiers.collect::<Result<_, _>>()?,
                })
            };
            let responses = data.responses.iter().map(response);
            book.set(unit.unit_type, responses.collect::<Result<_, _>>()?);
        }
        Ok(book.build())
    }

    /// Adds that each type's responses apply their modifiers with no action, as a damage applies
    /// them; an error for a modifier its package does not have comes with the responses' book.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder and an extension take the build's signature"
    )]
    pub(crate) fn applied_ways(
        cx: &BookCx<'_>,
        appliers: &mut ModifierAppliers,
    ) -> Result<(), BookError> {
        for unit in cx.standing() {
            let responses = unit.data.section::<CombatData>().into_iter();
            for response in responses.flat_map(|combat| &combat.responses) {
                for modifier in &response.modifiers {
                    appliers.apply(unit.package, modifier.as_str(), Way::NoAction);
                }
            }
        }
        Ok(())
    }
}
