use campfire_declarations::{BookCx, BookError, BookPlace, ById, ByIdBuilder, PerId};
use campfire_names::UnknownName;
use campfire_units::UnitTypes;
use campfire_values::{Named, Tag, UnitType};

use crate::vision_data::VisionData;

/// The tag of the hidden units a unit type's detection detects alone, of its `vision.detects`:
/// package data, not state (04-capabilities/vision.md, A detector may detect mines alone).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetectedTag(pub Tag);

impl PerId<UnitType> for DetectedTag {
    const SCRIPTS_ONLY: bool = false;
}

impl DetectedTag {
    /// The detected tag of each unit type whose `vision` section names one; an error for a tag
    /// the match does not have.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut book = ByIdBuilder::default();
        for unit in cx.types() {
            let vision = unit.data.section::<VisionData>();
            let Some(detects) = vision.and_then(|vision| vision.detects.as_ref()) else {
                continue;
            };
            let tag = tags.named(detects.as_str()).ok_or_else(|| {
                let at = BookPlace::UnitType(unit.place());
                BookError::unknown(unit.package, at, UnknownName::new(Tag::NAMES, detects))
            })?;
            book.set(unit.unit_type, Self(tag));
        }
        Ok(book.build())
    }
}
