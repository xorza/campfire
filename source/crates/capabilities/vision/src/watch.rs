use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::PerId;
use campfire_math::Num;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_units::UnitEntity;
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

/// How far a unit watches for enemies, in meters on the ground plane: the range its guard's
/// ranges scale (04-capabilities/vision.md, A unit watches to its own range).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Watch(Num);

impl Watch {
    /// `None` for a negative range.
    pub const fn new(range: Num) -> Option<Self> {
        if range.to_bits() < 0 {
            return None;
        }
        Some(Self(range))
    }

    pub const fn range(self) -> Num {
        self.0
    }
}

impl SimComponent for Watch {
    const NAME: &'static str = "vision.watch";
    type Host = UnitEntity;

    // Its decode keeps it at 0 or more.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

// A predicting client's chase ends a retaliation by its unit's watch.
impl Replication for Watch {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnChange;
}

/// A snapshot is untrusted, so a negative range fails to decode.
impl<'de> Deserialize<'de> for Watch {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(Num::deserialize(deserializer)?)
            .ok_or_else(|| D::Error::custom("a negative watch range"))
    }
}

impl PerId<UnitType> for Watch {
    const SCRIPTS_ONLY: bool = false;
}
