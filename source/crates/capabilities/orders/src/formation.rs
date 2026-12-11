use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{PlayerSlot, Tick};
use campfire_math::{Num, Vec3};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentPredicted};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// The formation a unit that walks holds, a part of it from its spawn: none, or its place in one
/// (04-capabilities/control.md, A formation is a part of its units).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Formation(Option<FormationPlace>);

/// A unit's place in a formation: the formation, and the unit's offset from its members' center
/// as they stood when it formed, `[x, z]`, which each move of the formation keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormationPlace {
    pub key: FormationKey,
    pub offset: [Num; 2],
}

/// Which formation a unit holds: the one the order that player `player_slot` sent `number`th in
/// tick `tick` made, so no two formations share one, as no two orders do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormationKey {
    pub tick: Tick,
    pub player_slot: PlayerSlot,
    pub number: u32,
}

impl Formation {
    /// In no formation.
    pub const NONE: Self = Self(None);

    pub(crate) const fn of(place: Option<FormationPlace>) -> Self {
        Self(place)
    }

    pub const fn get(self) -> Option<FormationPlace> {
        self.0
    }

    /// The formation it holds.
    pub fn key(self) -> Option<FormationKey> {
        self.0.map(|place| place.key)
    }
}

impl SimComponent for Formation {
    const NAME: &'static str = "orders.formation";
    type Host = UnitEntity;

    // Its offset is one of two places', each within the world's bound, so each axis lies within
    // twice the bound.
    fn check(&self, _: &World, _: Entity) -> bool {
        let bound = i128::from(Vec3::BOUND.to_bits()) * 2;
        self.0.is_none_or(|place| {
            place
                .offset
                .iter()
                .all(|axis| i128::from(axis.to_bits()).abs() <= bound)
        })
    }
}

/// Public, as the walk it shapes is, and sent predicted, as a predicting client gives its own
/// units' orders.
impl Replication for Formation {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}
