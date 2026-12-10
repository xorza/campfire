use std::slice;

use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_values::UnitType;

use crate::bodies::body_form::BodyForm;
use crate::bodies::collision_data::{CollisionData, VariationsData};
use crate::error::UnitTypeError;

/// A unit type's variations: the body of each, one of which every spawn of the type draws for its
/// unit, so every rule reads the one type, and the one body that holds them all
/// (04-capabilities/00-overview.md, A unit type may vary its units).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variations {
    bodies: Box<[BodyForm]>,
    bound: BodyForm,
}

impl Variations {
    /// The variations of `bodies`, in their order; `VariationCount` for none or more than 256,
    /// `VariationLayers` for bodies on layers apart, as one type moves on one layer, and
    /// `VariationBound` when no body a unit takes holds them all.
    pub fn new(bodies: impl IntoIterator<Item = BodyForm>) -> Result<Self, UnitTypeError> {
        let bodies: Box<[BodyForm]> = bodies.into_iter().collect();
        let Some((first, rest)) = bodies.split_first() else {
            return Err(UnitTypeError::VariationCount(0));
        };
        if bodies.len() > usize::from(u8::MAX) + 1 {
            return Err(UnitTypeError::VariationCount(bodies.len()));
        }
        let mut shape = first.shape();
        for body in rest {
            if body.layer() != first.layer() {
                return Err(UnitTypeError::VariationLayers);
            }
            shape = shape
                .covering(body.shape())
                .ok_or(UnitTypeError::VariationBound)?;
        }
        let bound = BodyForm::new(shape, first.layer());
        Ok(Self { bodies, bound })
    }

    /// The body of the variation at `place`; none past the last.
    pub fn get(&self, place: u8) -> Option<&BodyForm> {
        self.bodies.get(usize::from(place))
    }

    pub fn len(&self) -> usize {
        self.bodies.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bodies.is_empty()
    }

    pub fn iter(&self) -> slice::Iter<'_, BodyForm> {
        self.bodies.iter()
    }

    /// The least body that holds every variation, at one position and one angle, for what reads
    /// one body of the type, as a spawn's room before its draw
    /// (04-capabilities/00-overview.md, The type's body bounds its variations).
    pub const fn bound(&self) -> BodyForm {
        self.bound
    }

    /// The variations of each unit type that stands with `variations`, each body on its layer;
    /// an error for a type of a `collision` beside them, of a layer the mode does not declare,
    /// or of variations `new` refuses.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(variations) = unit.data.section::<VariationsData>() else {
                continue;
            };
            let fail = |problem| {
                let at = BookPlace::UnitType(unit.place());
                Err(BookError::rule(unit.package, at, problem))
            };
            if unit.data.section::<CollisionData>().is_some() {
                return fail(UnitTypeError::VariedCollision);
            }
            let bodies = (variations.0.iter())
                .map(|variation| variation.collision.form(cx, unit))
                .collect::<Result<Vec<_>, _>>()?;
            match Self::new(bodies) {
                Ok(variations) => book.set(unit.unit_type, variations),
                Err(problem) => return fail(problem),
            }
        }
        Ok(book.build())
    }
}

impl<'a> IntoIterator for &'a Variations {
    type Item = &'a BodyForm;
    type IntoIter = slice::Iter<'a, BodyForm>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl PerId<UnitType> for Variations {
    const SCRIPTS_ONLY: bool = false;
}
