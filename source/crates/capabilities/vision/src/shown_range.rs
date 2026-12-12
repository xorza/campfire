use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_math::Num;
use campfire_names::Filter;
use campfire_units::UnitTypes;
use campfire_values::{TagSet, UnitType};

use crate::vision_data::VisionData;

/// A unit type's look for every other group, package data and not state: its range, and the tags
/// its unit holds to be shown (04-capabilities/vision.md, A type may show itself).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownRange {
    pub range: Num,
    pub requires: Filter,
}

impl PerId<UnitType> for ShownRange {
    const SCRIPTS_ONLY: bool = false;
}

impl ShownRange {
    /// Its range while a unit of `tags` is shown, none else.
    pub(crate) fn range_for(self, tags: TagSet) -> Option<Num> {
        self.requires.selects_tags(tags).then_some(self.range)
    }

    /// The look of each unit type whose `vision` section shows it, its tags among the match's;
    /// an error for a tag the match does not have.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut book = ByIdBuilder::default();
        for unit in cx.types() {
            let Some(shown) = unit
                .data
                .section::<VisionData>()
                .and_then(|vision| vision.shown.as_ref())
            else {
                continue;
            };
            let requires = Filter::resolve(shown.requires.filter(), tags).map_err(|name| {
                BookError::unknown(unit.package, BookPlace::UnitType(unit.place()), name)
            })?;
            book.set(
                unit.unit_type,
                Self {
                    range: shown.range.get(),
                    requires,
                },
            );
        }
        Ok(book.build())
    }
}
