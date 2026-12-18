use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::{Distance, Num};
use campfire_units::{Body, BodyForm, Layer, MoveStep, Surface, Surfaces, Variations};
use campfire_values::UnitType;

use crate::error::NavigationDataError;
use crate::footing::Footing;
use crate::trampler::Trampler;

/// A kind of unit that walks, as routes see it: the layer it moves on, its body's radius, 0 for
/// one with no body, whether it tramples, as a trampler walks through each trampled static body
/// (04-capabilities/navigation.md, A trampler is a kind of walker), and the surfaces it moves on
/// (04-capabilities/navigation.md, A walker moves on its surfaces). The pathing grid keeps the
/// cells each kind may stand in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Walker {
    pub layer: Layer,
    pub radius: Distance,
    pub tramples: bool,
    pub surfaces: Surfaces,
}

impl Walker {
    /// The walker of a unit with `body`, a circle or none, that tramples or not, on `surfaces`;
    /// `None` for a box, which never walks.
    pub const fn of(body: Option<&Body>, tramples: bool, surfaces: Surfaces) -> Option<Self> {
        let radius = match body {
            Some(body) => match body.radius() {
                Some(radius) => Distance::new(radius).expect("a body's radius is from 0"),
                None => return None,
            },
            None => Distance::ZERO,
        };
        Some(Self {
            layer: Body::layer_of(body),
            radius,
            tramples,
            surfaces,
        })
    }

    /// The walker of a unit that walks, with `body`: a circle or none, as a box never walks,
    /// which `MoveStep`'s check holds of a snapshot too; that tramples or not, of `footing`.
    pub(crate) const fn walking(
        body: Option<&Body>,
        tramples: bool,
        footing: Option<&Footing>,
    ) -> Self {
        Self::of(body, tramples, Footing::surfaces(footing))
            .expect("a unit that walks has a circle for a body, or none")
    }

    /// The walker of a unit type of `form`, a circle or none, as its units' bodies make them, that
    /// tramples or not, on `surfaces`; `None` for a box. A circle's spawn angle turns nothing.
    pub fn of_form(form: Option<BodyForm>, tramples: bool, surfaces: Surfaces) -> Option<Self> {
        Self::of(
            form.map(|form| form.at(Num::ZERO)).as_ref(),
            tramples,
            surfaces,
        )
    }

    /// Whether it moves on the mode's first surface, the ground of every cell no wall of a surface
    /// covers.
    pub const fn grounded(&self) -> bool {
        self.surfaces.holds(Surface::FIRST)
    }
}

impl PerId<UnitType> for Walker {
    const SCRIPTS_ONLY: bool = false;
}

impl Walker {
    /// The kind of walker of each unit type that stands and walks, as its move step says, of the
    /// type's body, the largest of its variations for one that varies, trampling and on the
    /// surfaces as its type does; an error for one of a box body, or of a variation of one.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let bodies = cx.book::<ById<UnitType, BodyForm>>()?;
        let tramplers = cx.book::<ById<UnitType, Trampler>>()?;
        let footings = cx.book::<ById<UnitType, Footing>>()?;
        let variations = cx.book_if::<ById<UnitType, Variations>>()?;
        let steps = cx.book::<ById<UnitType, MoveStep>>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            if steps.get(unit.unit_type).is_none() {
                continue;
            }
            let boxed = || unit.at().rule(NavigationDataError::BoxWalks);
            let tramples = tramplers.get(unit.unit_type).is_some();
            let form = bodies.get(unit.unit_type).copied();
            let surfaces = Footing::surfaces(footings.get(unit.unit_type));
            let walker = Self::of_form(form, tramples, surfaces).ok_or_else(boxed)?;
            let of_type = variations.and_then(|variations| variations.get(unit.unit_type));
            if of_type.is_some_and(|forms| forms.iter().any(|form| form.shape().is_box())) {
                return Err(boxed());
            }
            book.set(unit.unit_type, walker);
        }
        Ok(book.build())
    }
}
