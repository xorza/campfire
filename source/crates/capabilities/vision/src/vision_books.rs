use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder};
use campfire_values::UnitType;

use crate::sight::Sight;
use crate::vision_data::VisionData;
use crate::watch::Watch;

impl Sight {
    /// The sight of each unit type with a `vision` section, a delivery type's among them.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let mut book = ByIdBuilder::default();
        for unit in cx.types() {
            if let Some(vision) = unit.data.section::<VisionData>() {
                book.set(unit.unit_type, vision.sight);
            }
        }
        Ok(book.build())
    }
}

impl Watch {
    /// The watch of each unit type with a `vision` section: its `watch_range`, else its sight
    /// (04-capabilities/vision.md, A unit watches to its own range).
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let mut book = ByIdBuilder::default();
        for unit in cx.types() {
            if let Some(vision) = unit.data.section::<VisionData>() {
                let watch = vision.watch.unwrap_or_else(|| {
                    Self::new(vision.sight.range()).expect("a sight is no negative watch")
                });
                book.set(unit.unit_type, watch);
            }
        }
        Ok(book.build())
    }
}
