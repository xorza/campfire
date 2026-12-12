use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::Distance;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_units::UnitEntity;
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::vision_data::VisionData;

/// How far a unit detects while its tags detect, in meters, where its type names it apart from
/// its sight (04-capabilities/vision.md, A detector has its own range).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DetectRange(Distance);

impl DetectRange {
    pub const fn new(range: Distance) -> Self {
        Self(range)
    }

    pub const fn get(self) -> Distance {
        self.0
    }

    /// The detection range of each unit type whose `vision` section names one.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let mut book = ByIdBuilder::default();
        for unit in cx.types() {
            if let Some(range) = unit
                .data
                .section::<VisionData>()
                .and_then(|vision| vision.detect)
            {
                book.set(unit.unit_type, Self::new(range));
            }
        }
        Ok(book.build())
    }
}

impl SimComponent for DetectRange {
    const NAME: &'static str = "vision.detect_range";
    type Host = UnitEntity;

    // Its decode keeps it at 0 or more.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for DetectRange {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}

impl PerId<UnitType> for DetectRange {
    const SCRIPTS_ONLY: bool = false;
}
