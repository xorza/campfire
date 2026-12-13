use bevy_ecs::entity::Entity;
use campfire_math::Num;
use campfire_sim::StableId;
use campfire_values::TrackId;

/// Experience a unit gains on a track, as a death or an effect gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ExperienceGrant {
    pub(crate) entity: Entity,
    pub(crate) id: StableId,
    pub(crate) track: TrackId,
    pub(crate) amount: Num,
}
