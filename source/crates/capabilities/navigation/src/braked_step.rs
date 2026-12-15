use bevy_ecs::change_detection::{DetectChangesMut, Mut};
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_math::Num;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{Replication, SentPredicted};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// The step a walker was let take in the last Move stage, as its brake or its turn held it, none
/// when it took its whole step: a walker behind it brakes to that step, the advance it reads of
/// it, so the order the walkers move in changes none of them, and its own stuck count counts that
/// step while it is braked behind a unit that moves (04-capabilities/navigation.md, A walker brakes
/// behind a unit that blocks it).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct BrakedStep(Option<Braked>);

impl BrakedStep {
    pub(crate) fn get(self) -> Option<Num> {
        self.0.map(|braked| braked.step)
    }

    /// The unit that stands that braked it to a stop, if one did.
    pub(crate) fn by(self) -> Option<StableId> {
        self.0?.by
    }

    /// Sets the brake of `last` to `braked`.
    pub(crate) fn set(last: &mut Mut<'_, Self>, braked: Option<Braked>) {
        last.set_if_neq(Self(braked));
    }
}

/// A step a walker was held to: how long, and the unit that stands that braked it to a stop,
/// touching it, if one did, which the walker moves aside once it is stuck
/// (04-capabilities/navigation.md, A stuck walker moves the friend that brakes it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Braked {
    pub(crate) step: Num,
    pub(crate) by: Option<StableId>,
}

impl Braked {
    /// The step a walker braked to touching a unit is let take at most: a bit, as the touch
    /// rounds within half a bit of each measure.
    pub(crate) const TOUCH: Num = Num::from_bits(1);

    /// Held to `step` by no unit that stands.
    pub(crate) const fn to(step: Num) -> Self {
        Self { step, by: None }
    }
}

impl SimComponent for BrakedStep {
    const NAME: &'static str = "navigation.braked_step";
    type Host = UnitEntity;

    // A step a walker is let take is no negative, and one that a unit braked it to is a stop.
    fn check(&self, _: &World, _: Entity) -> bool {
        self.0.is_none_or(|braked| {
            braked.step >= Num::ZERO && (braked.by.is_none() || braked.step <= Braked::TOUCH)
        })
    }
}

impl Replication for BrakedStep {
    const KIND: DataKind = DataKind::Prediction;
    type Sending = SentPredicted;
}
