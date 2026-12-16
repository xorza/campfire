use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_math::{Num, Vec3};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentPredicted};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// Where a unit of a sortie's airfield last stood, on the ground, none before it has one, which a
/// stranded unit circles as Zero Hour's jet keeps its `m_producerLocation`
/// (04-capabilities/airfields.md, A stranded jet circles where its airfield stood).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HomeAt(Option<Vec3>);

impl HomeAt {
    /// Its airfield stands at `at`, on the ground.
    pub(crate) const fn at(at: Vec3) -> Self {
        Self(Some(at.ground()))
    }

    /// Where its airfield last stood, none for none.
    pub const fn get(self) -> Option<Vec3> {
        self.0
    }
}

impl SimComponent for HomeAt {
    const NAME: &'static str = "airfields.home_at";
    type Host = UnitEntity;

    fn check(&self, _: &World, _: Entity) -> bool {
        self.0
            .is_none_or(|at| at.within_bound() && at.y == Num::ZERO)
    }
}

impl Replication for HomeAt {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}
